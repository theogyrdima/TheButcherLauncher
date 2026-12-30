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

pub fn draw_avatar_for(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    gradient: i64,
    presence: Option<bool>,
    bg: Color32,
) {
    p.circle_filled(center, radius + 1.2, card_stroke());
    let (a, b) = avatar_colors(gradient);
    let inner = radius - 0.6;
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
        return format!("Комната открыта · код {}", friend.join_code.trim());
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

enum PickerAction {
    Close,
    Invite(String),
    Respond(String, bool),
    Cancel(String),
    Join(String),
    LeaveTeam,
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

    // "Играть вместе" button in the header, right before the window controls.
    let play_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 82.0 - 162.0, rect.top() + 41.0 - 18.0),
        vec2(162.0, 36.0),
    );
    let pid = ui.id().with("header_play_together");
    let presp = ui.interact(play_rect, pid, Sense::click());
    let ph = ctx.animate_bool_with_time(pid.with("h"), presp.hovered(), 0.14);
    let open = app.play_picker_open;
    let fill = if open { Color32::from_rgb(228, 228, 233) } else { WHITE };
    p.rect_filled(play_rect, cr(18.0), fill);
    if ph > 0.004 {
        p.rect_filled(
            play_rect,
            cr(18.0),
            Color32::from_rgba_unmultiplied(0, 0, 0, (ph * 32.0).round() as u8),
        );
    }
    let dark = Color32::from_rgb(15, 15, 17);
    let label = "Играть вместе";
    let tw = text_width(&p, label, medium(12.8), 0.02);
    let content_w = 19.0 + tw;
    let start_x = play_rect.center().x - content_w * 0.5;
    icons::draw_icon(
        &p,
        Icon::Gamepad,
        Pos2::new(start_x + 7.0, play_rect.center().y),
        14.0,
        dark,
    );
    paint_text(
        &p,
        Pos2::new(start_x + 19.0, play_rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        label,
        medium(12.8),
        dark,
        0.02,
        f32::INFINITY,
        None,
    );
    let invites = app.friends.incoming_play_invites.len();
    if invites > 0 && !open {
        let badge = Rect::from_center_size(Pos2::new(play_rect.right() - 14.0, play_rect.top() + 4.0), vec2(20.0, 18.0));
        p.circle_filled(badge.center(), 10.0, fill);
        p.rect_filled(badge, cr(9.0), ACCENT_RED);
        paint_text(
            &p,
            badge.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            &if invites > 9 { "9+".to_owned() } else { invites.to_string() },
            bold(9.8),
            WHITE,
            0.02,
            f32::INFINITY,
            None,
        );
    }
    let play_clicked = presp.on_hover_cursor(CursorIcon::PointingHand).clicked();

    let content = content_rect_for(rect);
    draw_chat_embed(app, ui, &p, content);

    if app.play_picker_open {
        let mut action: Option<PickerAction> = None;
        draw_play_picker(app, ui, &ctx, rect, &mut action);
        if let Some(action) = action {
            match action {
                PickerAction::Close => app.close_play_picker(&ctx),
                PickerAction::Invite(id) => {
                    app.friends_play_invite(&id, &ctx);
                    app.close_play_picker(&ctx);
                }
                PickerAction::Respond(id, accept) => {
                    app.friends_play_respond(&id, accept, &ctx);
                    if accept {
                        app.close_play_picker(&ctx);
                    }
                }
                PickerAction::Cancel(id) => app.friends_play_cancel(&id, &ctx),
                PickerAction::Join(id) => {
                    app.friends_join_friend(&id, &ctx);
                    app.close_play_picker(&ctx);
                }
                PickerAction::LeaveTeam => app.friends_leave_team(&ctx),
            }
        }
    }

    if play_clicked {
        if app.play_picker_open {
            app.close_play_picker(&ctx);
        } else {
            app.open_play_picker(&ctx);
        }
    }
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
    let error = app.chat_embed.error.clone();
    if failed || error.is_some() {
        draw_chat_icon(p, center + vec2(0.0, -30.0), 28.0, MUTED);
        paint_text(
            p,
            center + vec2(0.0, 10.0),
            Align2::CENTER_CENTER,
            if failed && error.is_none() {
                "Встроенный раздел чатов недоступен"
            } else {
                "Не удалось открыть чаты TheButcherID"
            },
            semibold(16.5),
            INK,
            -0.2,
            content.width() - 80.0,
            None,
        );
        let detail = error.unwrap_or_else(|| {
            if failed {
                "Для страницы чатов нужен Microsoft Edge WebView2 Runtime. Установите его и перезапустите лаунчер.".to_owned()
            } else {
                "Проверьте подключение к интернету и попробуйте ещё раз.".to_owned()
            }
        });
        paint_text(
            p,
            center + vec2(0.0, 38.0),
            Align2::CENTER_CENTER,
            &detail,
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
            "Загрузка чатов TheButcherID…",
            medium(13.2),
            MUTED,
            0.02,
            content.width() - 80.0,
            None,
        );
    }
}

// ---------------------------------------------------------------------------
// Native Play Together friend picker (modal over the chats page)
// ---------------------------------------------------------------------------

fn draw_play_picker(
    app: &mut LauncherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    rect: Rect,
    action: &mut Option<PickerAction>,
) {
    let p = ui.painter().clone();
    let state = app.friends.clone();
    let busy = app.friends_busy;
    let loaded = app.friends_loaded;
    let error = app.friends_error.clone();

    // Dim backdrop over the whole page area; the modal itself is real matte glass.
    p.rect_filled(rect, cr(0.0), Color32::from_rgba_unmultiplied(6, 5, 9, 136));

    let incoming = state.incoming_play_invites.clone();
    let mut friends: Vec<FriendProfile> = state.friends.clone();
    friends.sort_by(|a, b| {
        let a_on = a.online || a.presence_online;
        let b_on = b.online || b.presence_online;
        b_on.cmp(&a_on)
            .then_with(|| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()))
    });
    let has_team = !state.team_members().is_empty();
    let team_count = state.team_members().len() + 1;
    let outgoing: Vec<String> = state
        .outgoing_play_invites
        .iter()
        .map(|f| f.id.clone())
        .collect();

    let gap = 8.0;
    let row_h = 62.0;
    let invite_h = 66.0;
    let mut content_h = 10.0;
    if !incoming.is_empty() {
        content_h += 30.0 + incoming.len() as f32 * (invite_h + gap) + 10.0;
    }
    content_h += 30.0;
    if !loaded {
        content_h += 88.0;
    } else if friends.is_empty() {
        content_h += 126.0;
    } else {
        content_h += friends.len() as f32 * (row_h + gap);
    }
    if has_team {
        content_h += 46.0;
    }
    content_h += 10.0;

    let header_h = 86.0;
    let footer_pad = 12.0;
    let max_view_h = 392.0;
    let view_h = content_h.min(max_view_h);
    let panel = Rect::from_center_size(
        rect.center() + vec2(0.0, 2.0),
        vec2(604.0, header_h + view_h + footer_pad + 8.0),
    );

    // Soft shadow + translucent matte glass from the launcher's menu texture.
    p.rect_filled(
        Rect::from_min_size(panel.min + vec2(0.0, 12.0), panel.size()),
        cr(26.0),
        Color32::from_rgba_unmultiplied(0, 0, 0, 96),
    );
    p.rect_filled(panel, cr(24.0), Color32::from_rgba_unmultiplied(19, 17, 24, 224));
    p.image(
        app.menu_glass_tex.id(),
        panel,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    p.rect_stroke(
        panel,
        cr(24.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        StrokeKind::Inside,
    );

    // ---- Header -------------------------------------------------------
    let icon_tile = Rect::from_min_size(Pos2::new(panel.left() + 22.0, panel.top() + 20.0), vec2(38.0, 38.0));
    p.rect_filled(icon_tile, cr(12.0), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
    p.rect_stroke(
        icon_tile,
        cr(12.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
        StrokeKind::Inside,
    );
    icons::draw_icon(&p, Icon::Gamepad, icon_tile.center(), 18.0, WHITE);
    paint_text(
        &p,
        Pos2::new(icon_tile.right() + 12.0, panel.top() + 31.0),
        Align2::LEFT_CENTER,
        "Играть вместе",
        semibold(19.0),
        INK,
        -0.3,
        f32::INFINITY,
        None,
    );
    paint_text(
        &p,
        Pos2::new(icon_tile.right() + 12.0, panel.top() + 53.0),
        Align2::LEFT_CENTER,
        "Пригласите друга — вы попадёте в одно лобби.",
        text(11.6),
        MUTED,
        0.01,
        panel.width() - 190.0,
        None,
    );

    let close_rect = Rect::from_min_size(Pos2::new(panel.right() - 20.0 - 32.0, panel.top() + 18.0), vec2(32.0, 32.0));
    let cid = ui.id().with("play_picker_close");
    let cresp = ui.interact(close_rect, cid, Sense::click());
    let ch = ctx.animate_bool_with_time(cid.with("h"), cresp.hovered(), 0.14);
    if ch > 0.004 {
        p.rect_filled(close_rect, cr(10.0), Color32::from_rgba_unmultiplied(255, 255, 255, (ch * 22.0).round() as u8));
    }
    icons::draw_icon(&p, Icon::Close, close_rect.center(), 15.0, mix(MUTED, WHITE, ch));
    if cresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *action = Some(PickerAction::Close);
    }
    p.line_segment(
        [
            Pos2::new(panel.left() + 22.0, panel.top() + 80.0),
            Pos2::new(panel.right() - 22.0, panel.top() + 80.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
    );

    // ---- Scrollable body ---------------------------------------------
    let view = Rect::from_min_max(
        Pos2::new(panel.left() + 20.0, panel.top() + header_h + 4.0),
        Pos2::new(panel.right() - 20.0, panel.bottom() - footer_pad - 4.0),
    );
    let view_w = view.width() - 7.0;
    let pointer_inside = ctx
        .input(|i| i.pointer.hover_pos())
        .map(|pos| view.contains(pos))
        .unwrap_or(false);
    let mut target = app.friends_scroll_target;
    if pointer_inside {
        let delta = ctx.input(|i| i.smooth_scroll_delta.y);
        if delta.abs() > 0.01 {
            target -= delta;
        }
    }
    let max_scroll = (content_h - view.height()).max(0.0);
    target = target.clamp(0.0, max_scroll);
    app.friends_scroll_target = target;
    app.friends_scroll = target;
    let scroll = target;
    let clip = ui.painter().with_clip_rect(view);
    let mut y = view.top() - scroll + 6.0;

    if let Some(err) = error {
        let row = Rect::from_min_size(Pos2::new(view.left(), y), vec2(view_w, 30.0));
        if row.intersects(view) {
            clip.rect_filled(row, cr(10.0), Color32::from_rgba_unmultiplied(255, 69, 58, 18));
            paint_text(
                &clip,
                Pos2::new(row.left() + 12.0, row.center().y),
                Align2::LEFT_CENTER,
                &format!("Ошибка друзей: {}", ellipsize_chars(&err, 62)),
                text(11.4),
                Color32::from_rgb(255, 154, 149),
                0.01,
                row.width() - 24.0,
                None,
            );
        }
        y += 36.0;
    }

    if !incoming.is_empty() {
        section_title(&clip, view.left(), y, "Приглашения сыграть", incoming.len());
        y += 30.0;
        for friend in &incoming {
            let row = Rect::from_min_size(Pos2::new(view.left(), y), vec2(view_w, invite_h));
            if row.bottom() > view.top() - 80.0 && row.top() < view.bottom() + 80.0 {
                clip.rect_filled(row, cr(14.0), Color32::from_rgba_unmultiplied(191, 140, 255, 18));
                clip.rect_stroke(
                    row,
                    cr(14.0),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(191, 140, 255, 60)),
                    StrokeKind::Inside,
                );
                draw_avatar(&clip, Pos2::new(row.left() + 34.0, row.center().y), 20.0, friend, Color32::from_rgb(27, 23, 34));
                paint_text(
                    &clip,
                    Pos2::new(row.left() + 62.0, row.top() + 23.0),
                    Align2::LEFT_CENTER,
                    &ellipsize_chars(&format!("{} приглашает сыграть", friend.display_name()), 30),
                    medium(13.4),
                    INK,
                    0.0,
                    row.width() - 282.0,
                    None,
                );
                let invite_detail = if friend.is_hosting_relay() {
                    format!("Комната открыта · код {}", friend.join_code.trim())
                } else {
                    "Создаёт комнату — подключение начнётся автоматически".to_owned()
                };
                paint_text(
                    &clip,
                    Pos2::new(row.left() + 62.0, row.top() + 43.0),
                    Align2::LEFT_CENTER,
                    &ellipsize_chars(&invite_detail, 44),
                    text(11.2),
                    MUTED,
                    0.01,
                    row.width() - 282.0,
                    None,
                );
                let decline = Rect::from_min_size(
                    Pos2::new(row.right() - 12.0 - 96.0, row.center().y - 16.0),
                    vec2(96.0, 32.0),
                );
                let join = Rect::from_min_size(
                    Pos2::new(decline.left() - 8.0 - 136.0, row.center().y - 16.0),
                    vec2(136.0, 32.0),
                );
                if draw_btn(ui, join, &Btn::primary("Присоединиться").with_icon(Icon::Gamepad).spec, !busy, &format!("pick_join_{}", friend.id)) {
                    *action = Some(PickerAction::Respond(friend.id.clone(), true));
                }
                if draw_btn(ui, decline, &Btn::secondary("Отклонить").spec, !busy, &format!("pick_decline_{}", friend.id)) {
                    *action = Some(PickerAction::Respond(friend.id.clone(), false));
                }
            }
            y += invite_h + gap;
        }
        y += 10.0;
    }

    section_title(&clip, view.left(), y, "Друзья", friends.len());
    y += 30.0;

    if !loaded {
        let row = Rect::from_min_size(Pos2::new(view.left(), y), vec2(view_w, 88.0));
        if row.intersects(view) {
            clip.rect_filled(row, cr(14.0), Color32::from_rgba_unmultiplied(0, 0, 0, 52));
            clip.rect_stroke(row, cr(14.0), Stroke::new(1.0_f32, card_stroke()), StrokeKind::Inside);
            icons::spinner(&clip, Pos2::new(row.center().x, row.top() + 32.0), 8.0, 2.0, app.time * 280.0, MUTED);
            paint_text(
                &clip,
                Pos2::new(row.center().x, row.top() + 60.0),
                Align2::CENTER_CENTER,
                "Загрузка друзей из TheButcherID…",
                text(11.8),
                MUTED,
                0.02,
                row.width() - 20.0,
                None,
            );
        }
    } else if friends.is_empty() {
        let row = Rect::from_min_size(Pos2::new(view.left(), y), vec2(view_w, 126.0));
        if row.intersects(view) {
            clip.rect_filled(row, cr(14.0), Color32::from_rgba_unmultiplied(0, 0, 0, 52));
            clip.rect_stroke(row, cr(14.0), Stroke::new(1.0_f32, card_stroke()), StrokeKind::Inside);
            let tile = Rect::from_center_size(Pos2::new(row.center().x, row.top() + 30.0), vec2(36.0, 36.0));
            clip.rect_filled(tile, cr(11.0), Color32::from_rgba_unmultiplied(255, 255, 255, 16));
            icons::draw_icon(&clip, Icon::Users, tile.center(), 17.0, MUTED);
            paint_text(
                &clip,
                Pos2::new(row.center().x, row.top() + 62.0),
                Align2::CENTER_CENTER,
                "Пока нет друзей",
                semibold(13.6),
                INK,
                0.0,
                row.width() - 20.0,
                None,
            );
            paint_text(
                &clip,
                Pos2::new(row.center().x, row.top() + 81.0),
                Align2::CENTER_CENTER,
                "Найдите друга по нику прямо в чате TheButcherID — поиск встроен в раздел «Чаты».",
                text(11.0),
                MUTED,
                0.02,
                row.width() - 50.0,
                Some(15.0),
            );
            let btn = Rect::from_center_size(Pos2::new(row.center().x, row.bottom() - 18.0), vec2(112.0, 28.0));
            if draw_btn(ui, btn, &Btn::secondary("К чатам").with_chat().spec, true, "picker_to_chats") {
                *action = Some(PickerAction::Close);
            }
        }
    } else {
        for friend in &friends {
            let row = Rect::from_min_size(Pos2::new(view.left(), y), vec2(view_w, row_h));
            if row.bottom() > view.top() - 80.0 && row.top() < view.bottom() + 80.0 {
                clip.rect_filled(row, cr(14.0), Color32::from_rgba_unmultiplied(0, 0, 0, 54));
                clip.rect_stroke(row, cr(14.0), Stroke::new(1.0_f32, card_stroke()), StrokeKind::Inside);
                let online = friend.online || friend.presence_online;
                draw_avatar(&clip, Pos2::new(row.left() + 35.0, row.center().y), 20.0, friend, Color32::from_rgb(16, 15, 19));
                let in_team = state.is_in_team(&friend.id);
                let is_outgoing = outgoing.iter().any(|id| *id == friend.id);
                let hosting = friend.is_hosting_relay();
                let (btn, enabled, kind_id): (Btn<'_>, bool, String) = if hosting {
                    (
                        Btn::primary("Присоединиться").with_icon(Icon::Gamepad),
                        !busy,
                        format!("pick_join_{}", friend.id),
                    )
                } else if in_team {
                    (
                        Btn::secondary("В команде").with_icon(Icon::Check),
                        false,
                        format!("pick_team_{}", friend.id),
                    )
                } else if is_outgoing {
                    (
                        Btn::secondary("Отменить").with_icon(Icon::Close),
                        !busy,
                        format!("pick_cancel_{}", friend.id),
                    )
                } else if online {
                    (
                        Btn::primary("Играть вместе").with_icon(Icon::Gamepad),
                        !busy,
                        format!("pick_invite_{}", friend.id),
                    )
                } else {
                    (
                        Btn::secondary("Не в сети"),
                        false,
                        format!("pick_offline_{}", friend.id),
                    )
                };
                let bw = btn_width(&p, &btn.spec).max(if hosting { 146.0 } else { 130.0 });
                let rect_btn = Rect::from_min_size(
                    Pos2::new(row.right() - 12.0 - bw, row.center().y - 16.0),
                    vec2(bw, 32.0),
                );
                let text_max = (rect_btn.left() - 10.0 - (row.left() + 64.0)).max(80.0);
                paint_text(
                    &clip,
                    Pos2::new(row.left() + 64.0, row.top() + 22.0),
                    Align2::LEFT_CENTER,
                    &ellipsize_chars(&friend.display_name(), 26),
                    medium(13.4),
                    INK,
                    0.0,
                    text_max,
                    None,
                );
                paint_text(
                    &clip,
                    Pos2::new(row.left() + 64.0, row.top() + 41.0),
                    Align2::LEFT_CENTER,
                    &ellipsize_chars(&format!("{} · {}", friend_label(friend), friend_status_line(friend)), 44),
                    text(11.1),
                    if online { MUTED } else { DIM },
                    0.01,
                    text_max,
                    None,
                );
                if draw_btn(ui, rect_btn, &btn.spec, enabled, &kind_id) {
                    if hosting {
                        *action = Some(PickerAction::Join(friend.id.clone()));
                    } else if is_outgoing {
                        *action = Some(PickerAction::Cancel(friend.id.clone()));
                    } else if online && !in_team {
                        *action = Some(PickerAction::Invite(friend.id.clone()));
                    }
                }
            }
            y += row_h + gap;
        }
    }

    if has_team {
        y += 4.0;
        let team_line = format!("В команде: {}", plural_team(team_count));
        paint_text(
            &clip,
            Pos2::new(view.left() + 4.0, y + 18.0),
            Align2::LEFT_CENTER,
            &team_line,
            text(11.2),
            MUTED,
            0.02,
            view_w - 110.0,
            None,
        );
        let leave_rect = Rect::from_min_size(
            Pos2::new(view.left() + view_w - 98.0, y + 2.0),
            vec2(98.0, 32.0),
        );
        if draw_btn(ui, leave_rect, &Btn::danger("Покинуть").spec, !busy, "picker_leave") {
            *action = Some(PickerAction::LeaveTeam);
        }
    }

    // Slim scrollbar.
    if max_scroll > 0.5 {
        let track = Rect::from_min_max(
            Pos2::new(panel.right() - 14.0, view.top() + 2.0),
            Pos2::new(panel.right() - 10.0, view.bottom() - 2.0),
        );
        p.rect_filled(track, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 14));
        let thumb_h = (track.height() * (view.height() / content_h.max(1.0))).clamp(28.0, track.height());
        let t = (scroll / max_scroll).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(
            Pos2::new(track.left(), track.top() + (track.height() - thumb_h) * t),
            vec2(track.width(), thumb_h),
        );
        p.rect_filled(thumb, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 80));
    }
}

fn plural_team(n: usize) -> String {
    let n_abs = n % 100;
    let form = if n % 10 == 1 && n_abs != 11 {
        "человек"
    } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&n_abs) {
        "человека"
    } else {
        "человек"
    };
    format!("{n} {form}")
}

fn section_title(p: &egui::Painter, left: f32, y: f32, title: &str, count: usize) {
    paint_text(
        p,
        Pos2::new(left + 4.0, y + 16.0),
        Align2::LEFT_CENTER,
        title,
        medium(12.0),
        MUTED,
        0.05,
        f32::INFINITY,
        None,
    );
    let tw = text_width(p, title, medium(12.0), 0.05);
    let badge = Rect::from_min_size(Pos2::new(left + 4.0 + tw + 6.0, y + 7.0), vec2(22.0, 18.0));
    p.rect_filled(badge, cr(9.0), Color32::from_rgba_unmultiplied(255, 255, 255, 22));
    paint_text(
        p,
        badge.center() + vec2(0.0, -0.5),
        Align2::CENTER_CENTER,
        &count.to_string(),
        bold(10.0),
        INK_SOFT,
        0.02,
        f32::INFINITY,
        None,
    );
}
