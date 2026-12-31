//! Minimalist "Играть вместе" menu in the style of the Home game options.
//! Opened only from the Home squad panel.

use crate::app::*;
use crate::theme::*;
use crate::fx::{ease_out_back, ease_out_cubic};
use crate::views::friends::ellipsize_chars;
use crate::views::home::squad_panel_rect;
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, vec2};

const ROW_H: f32 = 42.0;
const PANEL_W: f32 = 444.0;
const MAX_VIEW_H: f32 = 344.0;
const PAD: f32 = 10.0;

enum MenuAction {
    Close,
    Invite(String),
    Respond(String, bool),
    Cancel(String),
    Join(String),
    LeaveTeam,
    OpenChats,
}

struct Row {
    label: String,
    hint: String,
    action: Option<MenuAction>,
    enabled: bool,
    danger: bool,
    hint_color: Color32,
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, full: Rect) {
    if !app.play_picker_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let enter = ctx.animate_bool_with_time(ui.id().with("play_picker_enter"), true, 0.22);
    if enter <= 0.002 {
        return;
    }
    let eased = ease_out_cubic(enter);
    let scale = 0.96 + 0.04 * ease_out_back(enter);
    let state = app.friends.clone();
    let busy = app.friends_busy;
    let loaded = app.friends_loaded;
    let has_error = app.friends_error.is_some();

    let mut rows: Vec<Row> = Vec::new();

    // Incoming play invitations first.
    for friend in &state.incoming_play_invites {
        let name = friend.display_name();
        rows.push(Row {
            label: format!("Присоединиться — {}", ellipsize_chars(&name, 26)),
            hint: "Приглашение".to_owned(),
            action: Some(MenuAction::Respond(friend.id.clone(), true)),
            enabled: !busy,
            danger: false,
            hint_color: Color32::from_rgb(159, 240, 183),
        });
        rows.push(Row {
            label: format!("Отклонить приглашение — {}", ellipsize_chars(&name, 24)),
            hint: String::new(),
            action: Some(MenuAction::Respond(friend.id.clone(), false)),
            enabled: !busy,
            danger: true,
            hint_color: MUTED,
        });
    }

    // Friend list: simple option rows with an action hint on the right.
    let mut friends = state.friends.clone();
    friends.sort_by(|a, b| {
        let a_on = a.online || a.presence_online;
        let b_on = b.online || b.presence_online;
        b_on.cmp(&a_on)
            .then_with(|| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()))
    });
    if has_error {
        rows.push(Row {
            label: "Не удалось загрузить друзей".to_owned(),
            hint: String::new(),
            action: None,
            enabled: false,
            danger: true,
            hint_color: MUTED,
        });
    } else if !loaded {
        rows.push(Row {
            label: "Загрузка друзей…".to_owned(),
            hint: String::new(),
            action: None,
            enabled: false,
            danger: false,
            hint_color: MUTED,
        });
    } else if friends.is_empty() {
        rows.push(Row {
            label: "Пока нет друзей — открыть чаты".to_owned(),
            hint: "Открыть".to_owned(),
            action: Some(MenuAction::OpenChats),
            enabled: true,
            danger: false,
            hint_color: MUTED,
        });
    } else {
        for friend in &friends {
            let id = friend.id.clone();
            let online = friend.online || friend.presence_online;
            let in_team = state.is_in_team(&id);
            let outgoing = state.outgoing_play_invites.iter().any(|f| f.id == id);
            let (hint, action, enabled, hint_color) = if friend.is_hosting_relay() {
                (
                    "Присоединиться".to_owned(),
                    Some(MenuAction::Join(id.clone())),
                    !busy,
                    Color32::from_rgb(159, 240, 183),
                )
            } else if in_team {
                ("В команде".to_owned(), None, false, MUTED)
            } else if outgoing {
                (
                    "Отменить приглашение".to_owned(),
                    Some(MenuAction::Cancel(id.clone())),
                    !busy,
                    MUTED,
                )
            } else if online {
                (
                    "Играть вместе".to_owned(),
                    Some(MenuAction::Invite(id.clone())),
                    !busy,
                    INK_SOFT,
                )
            } else {
                ("Не в сети".to_owned(), None, false, DIM)
            };
            rows.push(Row {
                label: ellipsize_chars(&friend.display_name(), 24),
                hint,
                action,
                enabled,
                danger: false,
                hint_color,
            });
        }
    }

    if !state.team_members().is_empty() {
        rows.push(Row {
            label: "Покинуть команду".to_owned(),
            hint: String::new(),
            action: Some(MenuAction::LeaveTeam),
            enabled: !busy,
            danger: true,
            hint_color: MUTED,
        });
    }

    // Panel anchored just above the Home squad panel, like the game options.
    let hero = hero_rect();
    let squad = squad_panel_rect(hero, state.team_members().len() + 1);
    let content_h = rows.len().max(1) as f32 * ROW_H;
    let view_h = content_h.min(MAX_VIEW_H);
    let panel_h = view_h + PAD * 2.0;
    let base_panel = Rect::from_min_size(
        Pos2::new(squad.left(), squad.top() - 10.0 - panel_h),
        vec2(PANEL_W, panel_h),
    );
    let panel = Rect::from_min_size(
        Pos2::new(base_panel.left(), base_panel.bottom() - base_panel.height() * scale),
        vec2(base_panel.width() * scale, base_panel.height() * scale),
    )
    .translate(vec2(0.0, -(1.0 - eased) * 8.0));

    let mut menu_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(full)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    menu_ui.multiply_opacity(eased);
    let ui = &mut menu_ui;
    let p = ui.painter().clone();

    // Dim backdrop that blocks the page underneath.
    let block = ui.interact(full, ui.id().with("play_picker_block"), Sense::click());
    p.rect_filled(
        full,
        cr(22.0),
        Color32::from_rgba_unmultiplied(8, 6, 11, (104.0 * eased).round() as u8),
    );

    // Same matte-glass background as the sidebar, no drop shadow.
    crate::views::chrome::paint_sidebar_glass_panel(&p, &app.sidebar_glass_tex, panel, 20.0);

    let view = Rect::from_min_max(
        Pos2::new(panel.left() + 6.0, panel.top() + PAD),
        Pos2::new(panel.right() - 6.0, panel.bottom() - PAD),
    );
    let max_scroll = (content_h - view.height()).max(0.0);
    let pointer_inside = ctx
        .input(|i| i.pointer.hover_pos())
        .map(|pos| panel.contains(pos))
        .unwrap_or(false);
    let mut target = app.friends_scroll_target;
    if pointer_inside && max_scroll > 0.0 {
        let delta = ctx.input(|i| i.smooth_scroll_delta.y);
        if delta.abs() > 0.01 {
            target -= delta;
        }
    }
    target = target.clamp(0.0, max_scroll);
    app.friends_scroll_target = target;
    app.friends_scroll = target;
    let scroll = target;
    let clip = ui.painter().with_clip_rect(view);

    let mut chosen: Option<MenuAction> = None;
    let row_w = view.width() - if max_scroll > 0.5 { 8.0 } else { 0.0 };
    let mut y = view.top() - scroll;
    for (idx, row) in rows.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(view.left(), y), vec2(row_w, ROW_H));
        if rect.bottom() > view.top() - ROW_H && rect.top() < view.bottom() + ROW_H {
            let id = ui.id().with(("play_picker_row", idx));
            let resp = ui.interact(rect, id, if row.enabled { Sense::click() } else { Sense::hover() });
            let hovered = row.enabled && resp.hovered();
            let hov = ctx.animate_bool_with_time(id.with("h"), hovered, 0.12);
            if hov > 0.004 {
                clip.rect_filled(
                    rect,
                    cr(8.0),
                    Color32::from_rgba_unmultiplied(0, 0, 0, (hov * 96.0).round() as u8),
                );
            }
            let base_color = if row.danger {
                Color32::from_rgb(255, 150, 150)
            } else if row.enabled {
                Color32::from_rgb(202, 206, 216)
            } else {
                DIM
            };
            let color = if row.danger {
                mix(base_color, Color32::from_rgb(255, 186, 186), hov)
            } else {
                mix(base_color, WHITE, hov)
            };
            paint_text(
                &clip,
                Pos2::new(rect.left() + 12.0, rect.center().y - 0.5),
                Align2::LEFT_CENTER,
                &row.label,
                medium(13.6),
                color,
                0.03,
                row_w - 130.0,
                None,
            );
            if !row.hint.is_empty() {
                paint_text(
                    &clip,
                    Pos2::new(rect.right() - 12.0, rect.center().y - 0.5),
                    Align2::RIGHT_CENTER,
                    &row.hint,
                    text(11.2),
                    mix(row.hint_color, WHITE, hov * 0.5),
                    0.02,
                    140.0,
                    None,
                );
            }
            if row.enabled && resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if let Some(action) = &row.action {
                    chosen = Some(match action {
                        MenuAction::Close => MenuAction::Close,
                        MenuAction::Invite(id) => MenuAction::Invite(id.clone()),
                        MenuAction::Respond(id, accept) => MenuAction::Respond(id.clone(), *accept),
                        MenuAction::Cancel(id) => MenuAction::Cancel(id.clone()),
                        MenuAction::Join(id) => MenuAction::Join(id.clone()),
                        MenuAction::LeaveTeam => MenuAction::LeaveTeam,
                        MenuAction::OpenChats => MenuAction::OpenChats,
                    });
                }
            }
        }
        y += ROW_H;
    }

    if max_scroll > 0.5 {
        let track = Rect::from_min_max(
            Pos2::new(panel.right() - 10.0, view.top() + 2.0),
            Pos2::new(panel.right() - 6.0, view.bottom() - 2.0),
        );
        p.rect_filled(track, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 14));
        let thumb_h = (track.height() * (view.height() / content_h.max(1.0))).clamp(26.0, track.height());
        let t = (scroll / max_scroll).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(
            Pos2::new(track.left(), track.top() + (track.height() - thumb_h) * t),
            vec2(track.width(), thumb_h),
        );
        p.rect_filled(thumb, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 80));
    }

    // Clicking the dimmed backdrop closes the menu.
    if chosen.is_none() && block.clicked() {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !panel.contains(pos) {
                chosen = Some(MenuAction::Close);
            }
        }
    }

    if let Some(action) = chosen {
        match action {
            MenuAction::Close => app.close_play_picker(&ctx),
            MenuAction::Invite(id) => {
                app.friends_play_invite(&id, &ctx);
                app.close_play_picker(&ctx);
            }
            MenuAction::Respond(id, accept) => {
                app.friends_play_respond(&id, accept, &ctx);
                if accept {
                    app.close_play_picker(&ctx);
                }
            }
            MenuAction::Cancel(id) => app.friends_play_cancel(&id, &ctx),
            MenuAction::Join(id) => {
                app.friends_join_friend(&id, &ctx);
                app.close_play_picker(&ctx);
            }
            MenuAction::LeaveTeam => {
                app.friends_leave_team(&ctx);
            }
            MenuAction::OpenChats => {
                app.close_play_picker(&ctx);
                app.navigate_to(Page::Friends, &ctx, None);
            }
        }
        ctx.request_repaint();
    }
}
