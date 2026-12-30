//! Embedded TheButcherID MiBucks section.
//!
//! The launcher opens a one-time ticket URL in a transparent WebView2 child
//! window. The worker exchanges the ticket for a normal TheButcherID session
//! cookie and redirects to `/app/wallet?embed=launcher`; the injected CSS
//! turns the site's wallet page into a frameless section under the launcher
//! header. All data, admin balance controls and history still come straight
//! from TheButcherID.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;
use raw_window_handle::HasWindowHandle;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::http::Request;
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

pub fn disabled_by_env() -> bool {
    std::env::var_os("THE_BUTCHER_DISABLE_WEBVIEW").is_some()
        || std::env::var_os("THE_BUTCHER_DISABLE_MIBUCKS_WEBVIEW").is_some()
}

pub fn embed_url(ticket: &str) -> String {
    let base = crate::account::thebutcherid_base_url();
    format!(
        "{}/auth/launcher-embed?ticket={}",
        base.trim_end_matches('/'),
        crate::game_update::url_encode(ticket.trim())
    )
}

const INIT_SCRIPT: &str = r###"
(function () {
  function send(message) {
    try {
      if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(message);
    } catch (err) {}
  }
  function inject() {
    if (document.getElementById('tb-launcher-embed-style')) return;
    var style = document.createElement('style');
    style.id = 'tb-launcher-embed-style';
    style.textContent = [
      'html, body { background: transparent !important; }',
      '*, *::before, *::after { -webkit-user-select: none !important; user-select: none !important; }',
      'input, textarea, [contenteditable="true"], [contenteditable=""] { -webkit-user-select: text !important; user-select: text !important; }',
      'html { scroll-behavior: auto !important; }',
      'body { background: transparent !important; overflow-x: hidden !important; overflow-y: auto !important; }',
      '::-webkit-scrollbar { width: 8px; height: 8px; }',
      '::-webkit-scrollbar-track { background: transparent; }',
      '::-webkit-scrollbar-thumb { background: rgba(255,255,255,.16); border-radius: 999px; }',
      '::-webkit-scrollbar-thumb:hover { background: rgba(255,255,255,.28); }',
      '.dash { background: transparent !important; min-height: 0 !important; }',
      '.sidebar, .sidebar-scrim, .topbar, .bottom-nav { display: none !important; }',
      '.dash-main { margin-left: 0 !important; min-height: 0 !important; width: 100% !important; }',
      'html { zoom: 0.93; }',
      '.dash-content { max-width: none !important; width: 100% !important; margin: 0 !important; padding: 12px 20px 26px 12px !important; }',
      '.view-head { display: none !important; }',
      '.view { animation: none !important; }',
      '.app-loading, .app-error { background: transparent !important; min-height: 40vh !important; }',
      '.wallet-view .wallet-balance-side, .wallet-view .wallet-empty .btn { display: none !important; }',
      '.snow-overlay { opacity: .8; }'
    ].join('\n');
    (document.head || document.documentElement).appendChild(style);
  }
  if (document.documentElement) inject();
  document.addEventListener('DOMContentLoaded', function () {
    inject();
    send('ready');
  }, { once: true });
  window.addEventListener('load', function () { send('loaded'); });
  document.addEventListener('mousedown', function (e) {
    if (e.button !== 0) return;
    var t = e.target;
    if (!t || !t.closest) return;
    if (t.closest('input, textarea, select, button, a, label, summary, option, [role=\"button\"], [contenteditable=\"true\"], [contenteditable=\"\"]')) return;
    var root = document.documentElement;
    if (e.clientX >= root.clientWidth || e.clientY >= root.clientHeight) return;
    try { if (window.getSelection) window.getSelection().removeAllRanges(); } catch (err) {}
    send('drag');
  });
  document.addEventListener('keydown', function (e) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    var target = e.target;
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT' || target.isContentEditable)) return;
    var key = e.key;
    if (!key) return;
    if (key.length === 1) key = key.toUpperCase();
    if (key.length === 1 || key === 'Escape' || /^F([1-9]|1[0-2])$/.test(key)) {
      e.preventDefault();
      send('key:' + key);
    }
  });
})();
"###;

pub struct MibucksWebView {
    webview: WebView,
    inbox: Arc<Mutex<Vec<String>>>,
    ready: bool,
    visible: bool,
    bounds: (i32, i32, i32, i32),
}

impl MibucksWebView {
    pub fn create<W: HasWindowHandle>(
        window: &W,
        egui_ctx: &egui::Context,
        url: &str,
    ) -> Option<Self> {
        let inbox: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let ipc_inbox = Arc::clone(&inbox);
        let load_inbox = Arc::clone(&inbox);
        let repaint = egui_ctx.clone();
        let load_repaint = egui_ctx.clone();
        let data_dir = webview_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let mut web_context = WebContext::new(Some(data_dir));

        let allowed_base = crate::account::thebutcherid_base_url();
        let allowed_base = allowed_base.trim_end_matches('/').to_owned();

        let builder = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_url(url)
            .with_transparent(true)
            .with_visible(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false)
            .with_general_autofill_enabled(false)
            .with_initialization_script(INIT_SCRIPT)
            .with_navigation_handler(move |target| {
                target == "about:blank"
                    || target.starts_with(&format!("{allowed_base}/"))
                    || target == allowed_base
            })
            .with_on_page_load_handler(move |event, _url| {
                if matches!(event, PageLoadEvent::Finished) {
                    if let Ok(mut queue) = load_inbox.lock() {
                        queue.push("loaded".to_owned());
                    }
                    load_repaint.request_repaint();
                }
            })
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
            Ok(webview) => {
                // WebView2 may become visible on navigation even when created
                // with with_visible(false). Keep it explicitly hidden until
                // our own ready event arrives so the loading placeholder can
                // never show through the transparent page.
                let _ = webview.set_visible(false);
                Some(Self {
                    webview,
                    inbox,
                    ready: false,
                    visible: false,
                    bounds: (i32::MIN, i32::MIN, 0, 0),
                })
            }
            Err(err) => {
                eprintln!("[mibucks-webview] WebView2 unavailable, showing notice: {err}");
                None
            }
        }
    }

    pub fn take_events(&mut self) -> Vec<String> {
        let messages = self
            .inbox
            .lock()
            .map(|mut queue| std::mem::take(&mut *queue))
            .unwrap_or_default();
        let mut events = Vec::new();
        for message in messages {
            if message == "ready" || message == "loaded" {
                self.ready = true;
            } else {
                events.push(message);
            }
        }
        events
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn is_shown(&self) -> bool {
        self.visible
    }

    pub fn reload(&self) {
        let _ = self.webview.reload();
    }

    pub fn sync(&mut self, ctx: &egui::Context, visible_rect: Option<egui::Rect>) {
        if let Some(rect) = visible_rect {
            self.apply_bounds(ctx, rect);
        }
        if visible_rect.is_none() {
            self.hide();
            return;
        }
        if !self.ready {
            self.hide();
            return;
        }
        if let Some(_) = visible_rect {
            if !self.visible {
                let _ = self.webview.set_visible(true);
                self.visible = true;
            }
        }
    }

    fn hide(&mut self) {
        // Always call SetIsVisible(false): WebView2 can flip native visibility
        // on its own after navigation, so the `visible` flag alone is unsafe.
        let _ = self.webview.set_visible(false);
        if self.visible {
            self.bounds = (i32::MIN, i32::MIN, 0, 0);
            self.visible = false;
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

fn webview_data_dir() -> PathBuf {
    let dir = crate::settings::settings_dir().join("webview2").join("mibucks");
    if !dir.exists() {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let old = PathBuf::from(local)
                .join("TheButcherLauncher")
                .join("webview2-mibucks");
            if old.is_dir() {
                let _ = std::fs::create_dir_all(crate::settings::settings_dir());
                let _ = std::fs::rename(&old, &dir);
            }
        }
    }
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_url_has_ticket_and_init_script_hides_site_chrome() {
        let url = embed_url("abc123");
        assert!(url.contains("/auth/launcher-embed?ticket=abc123"));
        assert!(INIT_SCRIPT.contains(".sidebar"));
        assert!(INIT_SCRIPT.contains("transparent"));
        assert!(INIT_SCRIPT.contains("key:"));
    }
}
