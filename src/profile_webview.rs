//! Embedded TheButcherID profile card.
//!
//! The card is the real HTML/CSS/JS from the TheButcherID site (`.id-hero`
//! markup, gradient, decorative circles, 3D tilt, glare and shimmer), rendered
//! by WebView2 in a transparent child window on top of the launcher's Account
//! card rectangle. The logout confirmation is part of the same HTML page. If
//! WebView2 is unavailable the Account page shows a short notice instead of
//! painting any legacy card.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;
use raw_window_handle::HasWindowHandle;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::http::Request;
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

/// Transparent margin (logical px) around the card inside the webview bounds.
/// Must match the `#host` insets in `assets/profile_card.html`.
pub const MARGIN_X: f32 = 32.0;
pub const MARGIN_Y: f32 = 24.0;

/// True when the embedded card is disabled via `THE_BUTCHER_DISABLE_WEBVIEW`.
pub fn disabled_by_env() -> bool {
    std::env::var_os("THE_BUTCHER_DISABLE_WEBVIEW").is_some()
}

pub struct ProfileWebView {
    webview: WebView,
    inbox: Arc<Mutex<Vec<String>>>,
    ready: bool,
    visible: bool,
    bounds: (i32, i32, i32, i32),
    last_profile: String,
}

impl ProfileWebView {
    /// Create the hidden WebView2 child. Returns `None` if WebView2 is not
    /// installed or creation fails; the caller shows a short notice.
    pub fn create<W: HasWindowHandle>(window: &W, egui_ctx: &egui::Context) -> Option<Self> {
        let inbox: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let ipc_inbox = Arc::clone(&inbox);
        let repaint = egui_ctx.clone();
        let html = build_html();

        // Keep every launcher file inside the single TheButcherLauncher root
        // folder, including the WebView2 profile. A legacy
        // %LOCALAPPDATA%\TheButcherLauncher\webview2 folder is moved there
        // once if present.
        let data_dir = crate::settings::settings_dir().join("webview2");
        if !data_dir.exists() {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                let old = PathBuf::from(local).join("TheButcherLauncher").join("webview2");
                if old.is_dir() {
                    let _ = std::fs::create_dir_all(crate::settings::settings_dir());
                    let _ = std::fs::rename(&old, &data_dir);
                }
            }
        }
        let _ = std::fs::create_dir_all(&data_dir);
        let mut web_context = WebContext::new(Some(data_dir));

        let builder = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_html(html)
            .with_transparent(true)
            .with_visible(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false)
            .with_general_autofill_enabled(false)
            .with_ipc_handler(move |req: Request<String>| {
                let body = req.body().trim().to_owned();
                if !body.is_empty() {
                    if let Ok(mut queue) = ipc_inbox.lock() {
                        queue.push(body);
                    }
                }
                repaint.request_repaint();
            });

        match builder.build_as_child(window) {
            Ok(webview) => Some(Self {
                webview,
                inbox,
                ready: false,
                visible: false,
                bounds: (i32::MIN, i32::MIN, 0, 0),
                last_profile: String::new(),
            }),
            Err(err) => {
                eprintln!("[profile-webview] WebView2 unavailable, showing notice: {err}");
                None
            }
        }
    }

    /// Drain messages posted by the page (`ready`, `edit`, `logout_confirm`, `key:…`).
    pub fn take_events(&mut self) -> Vec<String> {
        let messages = self
            .inbox
            .lock()
            .map(|mut queue| std::mem::take(&mut *queue))
            .unwrap_or_default();
        let mut events = Vec::new();
        for message in messages {
            if message == "ready" {
                self.ready = true;
            } else {
                events.push(message);
            }
        }
        events
    }

    /// True while the HTML card is actually composited over the Account card.
    pub fn is_shown(&self) -> bool {
        self.visible
    }

    /// Synchronise the embedded card:
    /// - `visible_rect` — show at this expanded rect (egui points), or hide;
    /// - `profile_json` — JSON for `window.__tbSetProfile`, applied even while
    ///   the webview is hidden so preloading finishes before Account is opened.
    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        visible_rect: Option<egui::Rect>,
        profile_json: Option<&str>,
    ) {
        if let Some(rect) = visible_rect {
            self.apply_bounds(ctx, rect);
        }
        if !self.ready {
            if visible_rect.is_none() {
                self.hide();
            }
            return;
        }
        if let Some(json) = profile_json {
            if self.last_profile != json {
                let script = format!("window.__tbSetProfile({json});");
                if self.webview.evaluate_script(&script).is_ok() {
                    self.last_profile = json.to_owned();
                }
            }
        }
        match visible_rect {
            Some(_) => {
                if !self.visible {
                    let _ = self.webview.set_visible(true);
                    self.visible = true;
                }
            }
            None => self.hide(),
        }
    }

    fn hide(&mut self) {
        if self.visible {
            self.bounds = (i32::MIN, i32::MIN, 0, 0);
            let _ = self.webview.set_visible(false);
            self.visible = false;
            // Hand keyboard focus back so Esc / hotkeys reach the launcher.
            let _ = self.webview.focus_parent();
        }
    }

    fn apply_bounds(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let ppp = ctx.pixels_per_point().max(0.1);
        let x = (rect.min.x * ppp).round() as i32;
        let y = (rect.min.y * ppp).round() as i32;
        let w = (rect.width() * ppp).round().max(1.0) as i32;
        let h = (rect.height() * ppp).round().max(1.0) as i32;
        let key = (x, y, w, h);
        if key == self.bounds {
            return;
        }
        let bounds = Rect {
            position: PhysicalPosition::new(x, y).into(),
            size: PhysicalSize::new(w, h).into(),
        };
        if self.webview.set_bounds(bounds).is_ok() {
            self.bounds = key;
        }
    }
}

/// JSON consumed by `window.__tbSetProfile` in `assets/profile_card.html`.
pub fn profile_payload(profile: &crate::account::AccountProfile, confirm_preview: bool) -> String {
    let raw_avatar = profile.avatar_url.trim();
    let avatar_url = if raw_avatar.starts_with('/') {
        format!("{}{}", crate::account::thebutcherid_base_url(), raw_avatar)
    } else {
        raw_avatar.to_owned()
    };
    let email = profile.email.trim();
    serde_json::json!({
        "name": profile.display_name(),
        "handle": profile.handle(),
        "email": if email.is_empty() { "не указан" } else { email },
        "avatar_url": avatar_url,
        "avatar_gradient": profile.avatar_gradient_index(),
        "profile_card": normalize_profile_card(&profile.profile_card),
        "created_display": crate::views::account::format_profile_date(profile),
        "confirm_preview": confirm_preview,
    })
    .to_string()
}

/// TheButcherID card styles available in the shop. Unknown/empty values fall
/// back to `classic`, matching `activeCardStyle = user.profileCard || 'classic'`
/// on the website.
pub fn normalize_profile_card(raw: &str) -> &'static str {
    const STYLES: [&str; 19] = [
        "classic",
        "frost",
        "midnight",
        "mint",
        "sakura",
        "gold",
        "lavender",
        "aurora",
        "ember",
        "neon",
        "ruby",
        "platinum",
        "diamond",
        "amethyst",
        "sapphire",
        "emerald",
        "obsidian",
        "galaxy",
        "noir",
    ];
    let value = raw.trim().to_ascii_lowercase();
    STYLES
        .iter()
        .copied()
        .find(|style| *style == value)
        .unwrap_or("classic")
}

fn build_html() -> String {
    let fonts = format!(
        concat!(
            "@font-face{{font-family:\"Inter Variable\";font-style:normal;font-display:block;",
            "font-weight:100 900;src:url(data:font/woff2;base64,{}) format(\"woff2-variations\");",
            "unicode-range:U+0,U+20,U+A0,U+301,U+400-45F,U+490-491,U+4B0-4B1,U+2116}}\n",
            "@font-face{{font-family:\"Inter Variable\";font-style:normal;font-display:block;",
            "font-weight:100 900;src:url(data:font/woff2;base64,{}) format(\"woff2-variations\");",
            "unicode-range:U+0,U+20,U+A0,U+460-479,U+48?,U+492-49D,U+4A?,U+4B2-4FF,U+52F,U+20B4,U+2DFF,U+A69F}}\n",
            "@font-face{{font-family:\"Inter Variable\";font-style:normal;font-display:block;",
            "font-weight:100 900;src:url(data:font/woff2;base64,{}) format(\"woff2-variations\");",
            "unicode-range:U+0,U+20-7E,U+A0-AC,U+AE-FF,U+131,U+152-153,U+1D5-1D8,U+1DB-1DC,U+1DE-1DF,",
            "U+1FA-1FB,U+22A-22D,U+2BB-2BC,U+2C6,U+2DA,U+2DC,U+300-304,U+308-30A,U+323,U+327,",
            "U+1E08-1E09,U+1E2E-1E2F,U+1E4C-1E4F,U+1EA0-1EA1,U+1EA4-1EAD,U+1EB8-1EB9,",
            "U+1EBE-1EC7,U+1ECC-1ECD,U+1ED0-1ED9,U+2002,U+2009,U+200B,U+2013-2014,U+2018-201A,",
            "U+201C-201E,U+2022,U+2026,U+2032-2033,U+2039-203A,U+2044,U+20AC,U+2122,U+2191,U+2193,",
            "U+2212,U+FEFF}}"
        ),
        base64(include_bytes!("../assets/fonts/web/inter-cyrillic.woff2")),
        base64(include_bytes!("../assets/fonts/web/inter-cyrillic-ext.woff2")),
        base64(include_bytes!("../assets/fonts/web/inter-latin.woff2")),
    );
    include_str!("../assets/profile_card.html").replace("/*__FONT_FACES__*/", &fonts)
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_padding_correctly() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }

    #[test]
    fn profile_payload_and_html_match_site_card() {
        let profile = crate::account::AccountProfile::preview_thebutcher();
        let payload = profile_payload(&profile, false);
        let value: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(value["name"], "Дмитрий Волков");
        assert_eq!(value["handle"], "@butcher");
        assert_eq!(value["email"], "d.volkov@gmail.com");
        assert_eq!(value["profile_card"], "gold");
        assert_eq!(normalize_profile_card(""), "classic");
        assert_eq!(normalize_profile_card(" NOIR "), "noir");
        assert_eq!(normalize_profile_card("unknown"), "classic");
        let expected_date = crate::views::account::format_profile_date(&profile);
        assert_eq!(value["created_display"], expected_date);
        assert!(expected_date.contains("декабря 2026"));

        let html = build_html();
        assert!(html.contains("id=\"hero\""));
        assert!(html.contains("id-hero card-style-"));
        assert!(html.contains("card-style-noir"));
        assert!(html.contains("noir-hero-halo"));
        assert!(html.contains("noir-hero-emblem"));
        assert!(html.contains("noir-hero-stars"));
        assert!(html.contains("id-hero-holo"));
        assert!(html.contains("id-hero-glare"));
        assert!(html.contains("id-hero-sheen"));
        assert!(html.contains("applyCardStyle(p.profile_card)"));
        assert!(html.contains("id=\"confirm\""));
        assert!(html.contains("logout_confirm"));
        assert!(html.contains("data:font/woff2;base64,"));
        assert!(!html.contains("__FONT_FACES__"));
    }
}
