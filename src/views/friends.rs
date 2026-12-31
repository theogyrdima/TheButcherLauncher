//! Chats — the real TheButcherID chats section embedded through WebView2,
//! plus a native "Играть вместе" friend picker that keeps the launcher's
//! co-op squad functionality available on top of the site chat.

use crate::app::*;
use crate::friends::FriendProfile;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

const ACCENT_RED: Color32 = Color32::from_rgb(240, 100, 92);
const ONLINE_GREEN: Color32 = Color32::from_rgb(48, 209, 88);
const ONLINE_TEXT: Color32 = Color32::from_rgb(159, 240, 183);
const PLAY_PURPLE: Color32 = Color32::from_rgb(191, 140, 255);
const PLAY_TEXT: Color32 = Color32::from_rgb(227, 209, 255);

#[inline]
fn card_stroke() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 23)
}

/// Area occupied by the embedded TheButcherID chats page (below the header).
pub fn content_rect_for(page: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(page.left(), page.top() + 82.0),
        vec2(page.width(), page.height() - 82.0),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnKind {
    Primary,
    Secondary,
    DangerGhost,
    Dark,
}

struct BtnSpec<'a> {
    label: &'a str,
    kind: BtnKind,
    icon: Option<Icon>,
    chat_icon: bool,
}

struct Btn<'a> {
    spec: BtnSpec<'a>,
}

impl<'a> Btn<'a> {
    fn primary(label: &'a str) -> Self {
        Self { spec: BtnSpec { label, kind: BtnKind::Primary, icon: None, chat_icon: false } }
    }
    fn secondary(label: &'a str) -> Self {
        Self { spec: BtnSpec { label, kind: BtnKind::Secondary, icon: None, chat_icon: false } }
    }
    fn dark(label: &'a str) -> Self {
        Self { spec: BtnSpec { label, kind: BtnKind::Dark, icon: None, chat_icon: false } }
    }
    fn danger(label: &'a str) -> Self {
        Self { spec: BtnSpec { label, kind: BtnKind::DangerGhost, icon: None, chat_icon: false } }
    }
    fn with_icon(mut self, icon: Icon) -> Self {
        self.spec.icon = Some(icon);
        self
    }
    fn with_chat(mut self) -> Self {
        self.spec.chat_icon = true;
        self
    }
}

fn btn_icon_width(spec: &BtnSpec) -> f32 {
    if spec.icon.is_some() || spec.chat_icon {
        19.0
    } else {
        0.0
    }
}

fn btn_width(p: &egui::Painter, spec: &BtnSpec) -> f32 {
    let tw = text_width(p, spec.label, medium(12.8), 0.02);
    (tw + btn_icon_width(spec) + 28.0).max(64.0)
}

fn draw_btn(ui: &mut Ui, rect: Rect, spec: &BtnSpec, enabled: bool, id_salt: &str) -> bool {
    let id = ui.id().with(("friends_btn", id_salt));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let hover = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), resp.hovered() && enabled, 0.14);
    let p = ui.painter().clone();
    let (fill, text_color) = match spec.kind {
        BtnKind::Primary => (
            if enabled { WHITE } else { Color32::from_rgb(56, 56, 62) },
            if enabled { Color32::from_rgb(15, 15, 17) } else { DIM },
        ),
        BtnKind::Secondary => (
            if enabled { Color32::from_rgb(44, 44, 46) } else { Color32::from_rgb(32, 32, 35) },
            if enabled { INK } else { DIM },
        ),
        BtnKind::Dark => (
            if enabled { Color32::from_rgb(28, 28, 32) } else { Color32::from_rgb(26, 26, 29) },
            if enabled { INK } else { DIM },
        ),
        BtnKind::DangerGhost => (
            Color32::from_rgba_unmultiplied(255, 69, 58, 14),
            if enabled { Color32::from_rgb(255, 138, 132) } else { DIM },
        ),
    };
    p.rect_filled(rect, cr(rect.height() * 0.5), fill);
    if spec.kind == BtnKind::DangerGhost {
        p.rect_stroke(
            rect,
            cr(rect.height() * 0.5),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 69, 58, 44)),
            StrokeKind::Inside,
        );
    }
    if spec.kind == BtnKind::Dark || spec.kind == BtnKind::Secondary {
        p.rect_stroke(
            rect,
            cr(rect.height() * 0.5),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
            StrokeKind::Inside,
        );
    }
    if hover > 0.004 && enabled {
        let overlay = match spec.kind {
            BtnKind::Primary => Color32::from_rgba_unmultiplied(0, 0, 0, (hover * 40.0).round() as u8),
            _ => Color32::from_rgba_unmultiplied(255, 255, 255, (hover * 18.0).round() as u8),
        };
        p.rect_filled(rect, cr(rect.height() * 0.5), overlay);
    }
    let iw = btn_icon_width(spec);
    let galley = layout(&p, spec.label, medium(12.8), text_color, 0.02, f32::INFINITY, None);
    let total = iw + galley.size().x;
    let start_x = rect.center().x - total * 0.5;
    if iw > 0.0 {
        let center = Pos2::new(start_x + 7.0, rect.center().y);
        if spec.chat_icon {
            draw_chat_icon(&p, center, 14.0, text_color);
        } else if let Some(icon) = spec.icon {
            icons::draw_icon(&p, icon, center, 14.0, text_color);
        }
    }
    p.galley(
        Pos2::new(start_x + iw, rect.center().y - galley.size().y * 0.5 - 0.5),
        galley,
        text_color,
    );
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

pub fn draw_chat_icon(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let stroke = Stroke::new((size * 0.095).max(1.2), color);
    let r = Rect::from_center_size(center + vec2(0.0, -size * 0.06), vec2(size, size * 0.78));
    p.rect_stroke(r, cr(size * 0.26), stroke, StrokeKind::Inside);
    let tail = [
        Pos2::new(r.left() + size * 0.22, r.bottom()),
        Pos2::new(r.left() + size * 0.16, r.bottom() + size * 0.20),
        Pos2::new(r.left() + size * 0.40, r.bottom()),
    ];
    p.line_segment([tail[0], tail[1]], stroke);
    p.line_segment([tail[1], tail[2]], stroke);
}

fn avatar_colors(gradient: i64) -> (Color32, Color32) {
    const PAIRS: [(Color32, Color32); 6] = [
        (Color32::from_rgb(255, 153, 102), Color32::from_rgb(229, 50, 59)),
        (Color32::from_rgb(100, 210, 255), Color32::from_rgb(10, 108, 255)),
        (Color32::from_rgb(192, 132, 252), Color32::from_rgb(94, 92, 230)),
        (Color32::from_rgb(52, 211, 153), Color32::from_rgb(10, 143, 138)),
        (Color32::from_rgb(255, 200, 87), Color32::from_rgb(255, 122, 0)),
        (Color32::from_rgb(255, 107, 157), Color32::from_rgb(181, 23, 107)),
    ];
    let idx = ((gradient % PAIRS.len() as i64) + PAIRS.len() as i64) as usize % PAIRS.len();
    PAIRS[idx]
}

pub fn ellipsize_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        if ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn initials_of(name: &str) -> String {
    let mut parts = name.split_whitespace().filter(|p| !p.is_empty());
    let first = parts.next().unwrap_or("?");
    let second = parts.next();
    let mut out = String::new();
    if let Some(ch) = first.chars().find(|c| c.is_alphanumeric()) {
        out.extend(ch.to_uppercase());
    }
    if let Some(part) = second {
        if let Some(ch) = part.chars().find(|c| c.is_alphanumeric()) {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() {
        if let Some(ch) = name.chars().find(|c| c.is_alphanumeric()) {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() { "?".to_owned() } else { out }
}

/// Draws a square-cropped TheButcherID avatar photo clipped to a circle.
fn paint_avatar_photo(
    p: &egui::Painter,
    texture: &egui::TextureHandle,
    aspect: f32,
    center: Pos2,
    radius: f32,
) {
    let aspect = if aspect.is_finite() && aspect > 0.01 { aspect } else { 1.0 };
    let (u0, u1, v0, v1) = if aspect >= 1.0 {
        let half = 0.5 / aspect;
        (0.5 - half, 0.5 + half, 0.0, 1.0)
    } else {
        let half = 0.5 * aspect;
        (0.0, 1.0, 0.5 - half, 0.5 + half)
    };
    let uc = (u0 + u1) * 0.5;
    let vc = (v0 + v1) * 0.5;
    let segments = 40usize;
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.vertices.reserve(segments + 1);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: Pos2::new(uc, vc),
        color: Color32::WHITE,
    });
    for i in 0..segments {
        let a = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let (sa, ca) = a.sin_cos();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: center + vec2(ca, sa) * radius,
            uv: Pos2::new(
                uc + ca * (u1 - u0) * 0.5,
                vc + sa * (v1 - v0) * 0.5,
            ),
            color: Color32::WHITE,
        });
    }
    for i in 0..segments {
        let i1 = 1 + i as u32;
        let i2 = 1 + ((i + 1) % segments) as u32;
        mesh.indices.extend_from_slice(&[0, i1, i2]);
    }
    p.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
pub fn draw_avatar_for(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    gradient: i64,
    photo: Option<(&egui::TextureHandle, f32)>,
    presence: Option<bool>,
    bg: Color32,
) {
    p.circle_filled(center, radius + 1.2, card_stroke());
    let inner = radius - 0.6;
    if let Some((texture, aspect)) = photo {
        paint_avatar_photo(p, texture, aspect, center, inner);
        p.circle_stroke(
            center,
            inner,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
        );
    } else {
        let (a, b) = avatar_colors(gradient);
        p.circle_filled(center, inner, b);
        p.circle_filled(center + vec2(-inner * 0.30, -inner * 0.32), inner * 0.84, a);
        p.circle_filled(center + vec2(inner * 0.24, inner * 0.28), inner * 0.84, b.gamma_multiply(0.92));
        p.circle_filled(center, inner * 0.72, Color32::from_rgba_unmultiplied(12, 12, 15, 82));
        let initials = initials_of(name);
        let g = layout(p, &initials, bold((radius * 0.72).max(11.0)), WHITE, 0.15, f32::INFINITY, None);
        p.galley(
            Pos2::new(center.x - g.size().x * 0.5, center.y - g.size().y * 0.5 - 0.5),
            g,
            WHITE,
        );
    }
    if let Some(online) = presence {
        let dot = center + vec2(radius * 0.72, radius * 0.72);
        let dot_r = (radius * 0.25).clamp(4.0, 7.0);
        p.circle_filled(dot, dot_r + 2.0, bg);
        p.circle_filled(
            dot,
            dot_r,
            if online { ONLINE_GREEN } else { Color32::from_rgb(91, 91, 96) },
        );
    }
}

fn draw_avatar(p: &egui::Painter, center: Pos2, radius: f32, friend: &FriendProfile, bg: Color32) {
    draw_avatar_for(
        p,
        center,
        radius,
        &friend.display_name(),
        friend.avatar_gradient,
        None,
        Some(friend.online || friend.presence_online),
        bg,
    );
}

fn friend_label(friend: &FriendProfile) -> String {
    if !friend.handle().is_empty() {
        friend.handle()
    } else {
        friend.display_name()
    }
}

fn friend_status_line(friend: &FriendProfile) -> String {
    if friend.is_hosting_relay() {
        return "Комната открыта".to_owned();
    }
    if friend.presence_online && matches!(friend.presence_state.as_str(), "in_game" | "joined") {
        return "Играет в MiStrike".to_owned();
    }
    if friend.online || friend.presence_online {
        return "В сети".to_owned();
    }
    if let Some(last) = friend.last_seen_at.as_deref() {
        if let Some(dt) = chrono::DateTime::parse_from_rfc3339(last.trim())
            .ok()
            .map(|d| d.with_timezone(&chrono::Local))
        {
            let mins = (chrono::Local::now() - dt).num_minutes().max(0);
            if mins < 1 {
                return "Был(а) в сети только что".to_owned();
            }
            if mins < 60 {
                return format!("Был(а) в сети {mins} мин назад");
            }
            if mins < 1440 {
                return format!("Был(а) в сети {} ч назад", mins / 60);
            }
            return format!("Был(а) в сети {}", dt.format("%d.%m.%Y"));
        }
    }
    "Не в сети".to_owned()
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    chrome::page_header(app, ui, rect, "Чаты");

    // Refresh button beside the title.
    let title_w = text_width(&p, "Чаты", bold(30.0), -0.5);
    let refresh_rect = Rect::from_center_size(
        Pos2::new(rect.left() + title_w + 28.0, rect.top() + 39.0),
        vec2(28.0, 28.0),
    );
    let rid = ui.id().with("friends_refresh");
    let rresp = ui.interact(refresh_rect, rid, Sense::click());
    let rh = ctx.animate_bool_with_time(rid.with("h"), rresp.hovered(), 0.14);
    if rh > 0.004 {
        p.rect_filled(
            refresh_rect,
            cr(9.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, (rh * 20.0).round() as u8),
        );
    }
    icons::draw_icon(&p, Icon::Refresh, refresh_rect.center(), 15.0, mix(MUTED, WHITE, rh));
    if rresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        app.refresh_chat_embed(&ctx);
    }

    let content = content_rect_for(rect);
    draw_chat_embed(app, ui, &p, content);

}

fn draw_chat_embed(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, content: Rect) {
    let disabled = {
        #[cfg(windows)]
        {
            crate::chat_webview::disabled_by_env()
        }
        #[cfg(not(windows))]
        {
            true
        }
    };
    #[cfg(windows)]
    if app.chat_embed.webview.is_some() {
        return;
    }

    p.rect_filled(content, cr(20.0), CARD);
    p.rect_stroke(
        content,
        cr(20.0),
        Stroke::new(1.0_f32, card_stroke()),
        StrokeKind::Inside,
    );
    let center = Pos2::new(content.center().x, content.center().y - 10.0);
    let failed = app.chat_embed.failed || disabled;
    let has_error = app.chat_embed.error.is_some();
    if failed || has_error {
        draw_chat_icon(p, center + vec2(0.0, -30.0), 28.0, MUTED);
        paint_text(
            p,
            center + vec2(0.0, 10.0),
            Align2::CENTER_CENTER,
            "Чаты недоступны",
            semibold(16.5),
            INK,
            -0.2,
            content.width() - 80.0,
            None,
        );
        paint_text(
            p,
            center + vec2(0.0, 38.0),
            Align2::CENTER_CENTER,
            "Не удалось загрузить чаты. Проверьте подключение к интернету и попробуйте ещё раз.",
            text(12.2),
            MUTED,
            0.02,
            content.width() - 150.0,
            Some(18.0),
        );
        let retry = Rect::from_center_size(center + vec2(0.0, 84.0), vec2(142.0, 36.0));
        if draw_btn(
            ui,
            retry,
            &Btn::primary("Повторить").spec,
            !disabled,
            "chat_embed_retry",
        ) {
            app.retry_chat_embed(ui.ctx());
        }
    } else {
        icons::spinner(
            p,
            Pos2::new(center.x, center.y - 24.0),
            10.0,
            2.4,
            app.time * 260.0,
            MUTED,
        );
        paint_text(
            p,
            center + vec2(0.0, 10.0),
            Align2::CENTER_CENTER,
            "Загрузка чатов…",
            medium(13.2),
            MUTED,
            0.02,
            content.width() - 80.0,
            None,
        );
    }
}
