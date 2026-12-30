//! Friends - add friends by TheButcherID nickname, accept requests, see who is
//! online, and play MiStrike together. All state lives in TheButcherID and is
//! polled/heartbeat-synced; the game receives host/join commands through the
//! launcher data folder.

use crate::app::*;
use crate::fx;
use crate::friends::FriendProfile;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, vec2};

const ADD_CARD_H: f32 = 94.0;
const GAP: f32 = 12.0;
const ROW_GAP: f32 = 8.0;

pub fn add_card_rect_for(page: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(page.left(), page.top() + 82.0),
        vec2(page.width(), ADD_CARD_H),
    )
}

pub fn list_rect_for(page: Rect) -> Rect {
    let add = add_card_rect_for(page);
    Rect::from_min_max(
        Pos2::new(page.left(), add.bottom() + GAP),
        Pos2::new(page.right(), page.bottom()),
    )
}

enum UiAction {
    Add,
    Respond(String, bool),
    Cancel(String),
    Remove(String),
    PlayInvite(String),
    PlayRespond(String, bool),
    PlayCancel(String),
    PlayEnd(String),
    JoinFriend(String),
}

fn action_button(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    primary: bool,
    enabled: bool,
    id_salt: &str,
) -> bool {
    let id = ui.id().with(("friends_btn", id_salt));
    let resp = ui.interact(rect, id, Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), resp.hovered() && enabled, 0.14);
    let p = ui.painter().clone();
    let text_color = if !enabled {
        DIM
    } else if primary {
        Color32::from_rgb(15, 15, 17)
    } else {
        INK_SOFT
    };
    if primary {
        p.rect_filled(rect, cr(10.0), if enabled { WHITE } else { Color32::from_rgb(56, 56, 62) });
        if hover > 0.004 {
            p.rect_filled(
                rect,
                cr(10.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, (hover * 52.0).round() as u8),
            );
        }
    } else {
        let base = Color32::from_rgb(27, 27, 32);
        p.rect_filled(rect, cr(10.0), base);
        if hover > 0.004 {
            p.rect_filled(
                rect,
                cr(10.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, (hover * 22.0).round() as u8),
            );
        }
    }
    let galley = layout(&p, label, medium(12.6), text_color, 0.05, f32::INFINITY, None);
    p.galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5 - 0.5,
        ),
        galley,
        text_color,
    );
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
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

fn draw_avatar(p: &egui::Painter, center: Pos2, radius: f32, friend: &FriendProfile) {
    let (a, b) = avatar_colors(friend.avatar_gradient);
    let mid = pos2_lerp(center + vec2(-radius * 0.5, -radius * 0.5), center + vec2(radius * 0.5, radius * 0.5), 0.5);
    p.circle_filled(center + vec2(-radius * 0.28, -radius * 0.30), radius * 0.82, a.gamma_multiply(0.92));
    p.circle_filled(center + vec2(radius * 0.30, radius * 0.34), radius * 0.82, b.gamma_multiply(0.92));
    let _ = mid;
    p.circle_filled(center, radius * 0.92, Color32::from_rgba_unmultiplied(12, 12, 15, 126));
    let initials = friend.initials();
    let g = layout(p, &initials, bold(radius * 0.78), WHITE, 0.2, f32::INFINITY, None);
    p.galley(
        Pos2::new(center.x - g.size().x * 0.5, center.y - g.size().y * 0.5 - 0.5),
        g,
        WHITE,
    );
}

fn pos2_lerp(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    Pos2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn friend_label(friend: &FriendProfile) -> String {
    if !friend.handle().is_empty() {
        friend.handle()
    } else {
        friend.display_name()
    }
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();
    chrome::page_header(app, ui, rect, "Друзья");

    let title_w = text_width(&p, "Друзья", bold(30.0), -0.5);
    let refresh_rect = Rect::from_center_size(
        Pos2::new(rect.left() + title_w + 28.0, rect.top() + 39.0),
        vec2(28.0, 28.0),
    );
    let rid = ui.id().with("friends_refresh");
    let rresp = ui.interact(refresh_rect, rid, Sense::click());
    let rh = ui.ctx().animate_bool_with_time(rid.with("h"), rresp.hovered(), 0.14);
    if rh > 0.004 {
        p.rect_filled(
            refresh_rect,
            cr(9.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, (rh * 20.0).round() as u8),
        );
    }
    icons::draw_icon(&p, Icon::Refresh, refresh_rect.center(), 15.0, mix(MUTED, WHITE, rh));
    if rresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        app.friends_poll_at = std::time::Instant::now() - std::time::Duration::from_secs(60);
        ui.ctx().request_repaint();
    }

    let add_rect = add_card_rect_for(rect);
    fx::card(&p, add_rect, 16.0, CARD);
    icons::draw_icon(
        &p,
        Icon::Users,
        Pos2::new(add_rect.left() + 22.0, add_rect.top() + 21.0),
        14.0,
        WHITE,
    );
    paint_text(
        &p,
        Pos2::new(add_rect.left() + 38.0, add_rect.top() + 21.0),
        Align2::LEFT_CENTER,
        "Добавить друга",
        medium(12.6),
        INK_SOFT,
        0.1,
        f32::INFINITY,
        None,
    );

    // Top-right status: current room / game or add error.
    if let Some(err) = app.friends_error.clone() {
        paint_text(
            &p,
            Pos2::new(add_rect.right() - 22.0, add_rect.top() + 21.0),
            Align2::RIGHT_CENTER,
            &err,
            text(12.0),
            ERROR,
            0.0,
            420.0,
            None,
        );
    } else if let Some(coop) = app.coop.clone() {
        if !coop.error.is_empty() {
            paint_text(
                &p,
                Pos2::new(add_rect.right() - 22.0, add_rect.top() + 21.0),
                Align2::RIGHT_CENTER,
                &format!("Сетевая игра: {}", coop.error),
                text(12.0),
                ERROR,
                0.0,
                440.0,
                None,
            );
        } else if coop.hosting_relay() {
            let label = format!("Ваша комната: {}", coop.join_code);
            let w = text_width(&p, &label, medium(12.2), 0.02);
            let x = add_rect.right() - 22.0;
            icons::status_dot(
                &p,
                Pos2::new(x - w - 9.0, add_rect.top() + 21.0),
                3.2,
                GREEN,
                app.time,
                1.0,
                false,
                0.0,
            );
            paint_text(
                &p,
                Pos2::new(x, add_rect.top() + 21.0),
                Align2::RIGHT_CENTER,
                &label,
                medium(12.2),
                WHITE,
                0.05,
                f32::INFINITY,
                None,
            );
        } else if app.running.is_some() && !coop.state.is_empty() {
            paint_text(
                &p,
                Pos2::new(add_rect.right() - 22.0, add_rect.top() + 21.0),
                Align2::RIGHT_CENTER,
                "MiStrike запущен",
                text(12.0),
                MUTED,
                0.02,
                f32::INFINITY,
                None,
            );
        }
    }

    let input_rect = Rect::from_min_size(
        Pos2::new(add_rect.left() + 22.0, add_rect.top() + 42.0),
        vec2(add_rect.width() - 44.0 - 152.0 - 10.0, 38.0),
    );
    let edit = widgets::text_input(
        ui,
        input_rect,
        "friends_nick",
        &mut app.friends_nick_input,
        "@ник в TheButcherID",
        app.time,
        false,
        false,
    );
    // A single-line TextEdit gives up focus on Enter (lost_focus), so check
    // both lost_focus and the Enter key event (the documented egui pattern).
    let enter_pressed = (edit.lost_focus() || edit.has_focus())
        && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if enter_pressed {
        ui.memory_mut(|m| m.stop_text_input());
    }
    let add_btn_rect = Rect::from_min_size(
        Pos2::new(input_rect.right() + 10.0, input_rect.top()),
        vec2(152.0, 38.0),
    );
    let can_add = !app.friends_busy && !app.friends_nick_input.trim().is_empty();
    let add_clicked = action_button(ui, add_btn_rect, "Добавить", true, can_add, "add_friend");

    let mut action: Option<UiAction> = None;
    if add_clicked || (enter_pressed && can_add) {
        action = Some(UiAction::Add);
    }

    // Snapshot state for drawing so action methods can borrow `app` later.
    let state = app.friends.clone();
    let busy = app.friends_busy;
    let loaded = app.friends_loaded;
    let scroll_offset = app.friends_scroll;
    let auto_join = app.friends_auto_join.clone();
    let play_sessions = state.play_sessions.clone();

    let list_rect = list_rect_for(rect);

    // Content height.
    let mut content_h = 0.0_f32;
    if auto_join.is_some() {
        content_h += 52.0 + ROW_GAP;
    }
    let coop_error = app
        .coop
        .as_ref()
        .map(|c| !c.error.is_empty())
        .unwrap_or(false);
    if coop_error {
        content_h += 50.0 + ROW_GAP;
    }
    if !state.incoming_play_invites.is_empty() {
        content_h += state.incoming_play_invites.len() as f32 * (84.0 + ROW_GAP);
    }
    if !state.incoming_requests.is_empty() {
        content_h += state.incoming_requests.len() as f32 * (72.0 + ROW_GAP);
    }
    if !state.outgoing_requests.is_empty() {
        content_h += state.outgoing_requests.len() as f32 * (62.0 + ROW_GAP);
    }
    content_h += 30.0;
    if state.friends.is_empty() {
        content_h += if !loaded { 120.0 } else { 152.0 };
    } else {
        content_h += state.friends.len() as f32 * (72.0 + ROW_GAP);
    }
    content_h += 8.0;

    // Wheel scrolling over the list.
    let pointer_inside = ui
        .ctx()
        .input(|i| i.pointer.hover_pos())
        .map(|pos| list_rect.contains(pos))
        .unwrap_or(false);
    if pointer_inside {
        let delta = ui.ctx().input(|i| i.smooth_scroll_delta.y);
        if delta.abs() > 0.01 {
            app.friends_scroll_target -= delta;
        }
    }
    let max_scroll = (content_h - list_rect.height()).max(0.0);
    app.friends_scroll_target = app.friends_scroll_target.clamp(0.0, max_scroll);
    app.friends_scroll = app.friends_scroll.clamp(0.0, max_scroll);
    let scroll = scroll_offset.clamp(0.0, max_scroll);

    // Clipped drawing painter.
    let cp = ui.painter().with_clip_rect(list_rect);
    let mut y = list_rect.top() - scroll;
    let left = list_rect.left();
    let width = list_rect.width();
    let mut interact = |rect: Rect, id: (&str, usize), action_value: UiAction| {
        let _ = (rect, id, action_value);
    };
    let _ = &mut interact;

    let mut draw_row = |row_h: f32, y: &mut f32| -> Option<Rect> {
        let row = Rect::from_min_size(Pos2::new(left, *y), vec2(width, row_h));
        *y += row_h + ROW_GAP;
        if row.bottom() < list_rect.top() - 2.0 || row.top() > list_rect.bottom() + 2.0 {
            None
        } else {
            Some(row)
        }
    };

    if auto_join.is_some() {
        if let Some(row) = draw_row(52.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            icons::spinner(
                &cp,
                Pos2::new(row.left() + 28.0, row.center().y),
                8.0,
                2.0,
                app.time * 280.0,
                WHITE,
            );
            let name = auto_join
                .as_ref()
                .map(|id| {
                    state
                        .friend(id)
                        .map(friend_label)
                        .unwrap_or_else(|| "другу".to_owned())
                })
                .unwrap_or_default();
            paint_text(
                &cp,
                Pos2::new(row.left() + 50.0, row.center().y),
                Align2::LEFT_CENTER,
                &format!("Подключаемся к комнате {name}…"),
                medium(13.5),
                INK,
                0.02,
                row.width() - 80.0,
                None,
            );
        }
    }

    if let Some(coop) = app.coop.as_ref().filter(|c| !c.error.is_empty()).cloned() {
        if let Some(row) = draw_row(50.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            icons::draw_icon(
                &cp,
                Icon::Alert,
                Pos2::new(row.left() + 26.0, row.center().y),
                16.0,
                ERROR,
            );
            paint_text(
                &cp,
                Pos2::new(row.left() + 48.0, row.center().y),
                Align2::LEFT_CENTER,
                &format!("Сетевая игра: {}", coop.error),
                medium(13.2),
                ERROR,
                0.01,
                row.width() - 72.0,
                None,
            );
        }
    }

    for friend in &state.incoming_play_invites {
        if let Some(row) = draw_row(84.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            icons::draw_icon(
                &cp,
                Icon::Gamepad,
                Pos2::new(row.left() + 30.0, row.center().y),
                20.0,
                WHITE,
            );
            let title = format!("{} приглашает сыграть", friend_label(friend));
            paint_text(
                &cp,
                Pos2::new(row.left() + 56.0, row.top() + 28.0),
                Align2::LEFT_CENTER,
                &title,
                medium(14.5),
                INK,
                0.02,
                row.width() - 400.0,
                None,
            );
            let detail = if friend.is_hosting_relay() {
                format!("Комната открыта · код {}", friend.join_code.trim())
            } else {
                "Создаёт комнату — подключение начнётся автоматически".to_owned()
            };
            paint_text(
                &cp,
                Pos2::new(row.left() + 56.0, row.top() + 52.0),
                Align2::LEFT_CENTER,
                &detail,
                text(12.6),
                MUTED,
                0.01,
                row.width() - 400.0,
                None,
            );
            let decline_rect = Rect::from_center_size(
                Pos2::new(row.right() - 20.0 - 52.0, row.center().y),
                vec2(104.0, 32.0),
            );
            let join_rect = Rect::from_center_size(
                Pos2::new(decline_rect.left() - 8.0 - 78.0, row.center().y),
                vec2(156.0, 32.0),
            );
            if action_button(
                ui,
                join_rect,
                "Присоединиться",
                true,
                !busy,
                &format!("invite_join_{}", friend.id),
            ) {
                action = Some(UiAction::PlayRespond(friend.id.clone(), true));
            }
            if action_button(
                ui,
                decline_rect,
                "Отклонить",
                false,
                !busy,
                &format!("invite_decline_{}", friend.id),
            ) {
                action = Some(UiAction::PlayRespond(friend.id.clone(), false));
            }
        }
    }

    for friend in &state.incoming_requests {
        if let Some(row) = draw_row(72.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            let title = format!("{} хочет добавить в друзья", friend_label(friend));
            paint_text(
                &cp,
                Pos2::new(row.left() + 22.0, row.top() + 26.0),
                Align2::LEFT_CENTER,
                &title,
                medium(14.2),
                INK,
                0.02,
                row.width() - 300.0,
                None,
            );
            paint_text(
                &cp,
                Pos2::new(row.left() + 22.0, row.top() + 48.0),
                Align2::LEFT_CENTER,
                &friend.display_name(),
                text(12.3),
                MUTED,
                0.01,
                row.width() - 300.0,
                None,
            );
            let decline_rect = Rect::from_center_size(
                Pos2::new(row.right() - 20.0 - 52.0, row.center().y),
                vec2(104.0, 32.0),
            );
            let accept_rect = Rect::from_center_size(
                Pos2::new(decline_rect.left() - 8.0 - 52.0, row.center().y),
                vec2(104.0, 32.0),
            );
            if action_button(
                ui,
                accept_rect,
                "Принять",
                true,
                !busy,
                &format!("req_accept_{}", friend.id),
            ) {
                action = Some(UiAction::Respond(friend.id.clone(), true));
            }
            if action_button(
                ui,
                decline_rect,
                "Отклонить",
                false,
                !busy,
                &format!("req_decline_{}", friend.id),
            ) {
                action = Some(UiAction::Respond(friend.id.clone(), false));
            }
        }
    }

    for friend in &state.outgoing_requests {
        if let Some(row) = draw_row(62.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            let title = format!("Заявка отправлена · {}", friend_label(friend));
            paint_text(
                &cp,
                Pos2::new(row.left() + 22.0, row.center().y),
                Align2::LEFT_CENTER,
                &title,
                medium(13.6),
                INK_SOFT,
                0.01,
                row.width() - 180.0,
                None,
            );
            let cancel_rect = Rect::from_center_size(
                Pos2::new(row.right() - 20.0 - 52.0, row.center().y),
                vec2(104.0, 32.0),
            );
            if action_button(
                ui,
                cancel_rect,
                "Отменить",
                false,
                !busy,
                &format!("req_cancel_{}", friend.id),
            ) {
                action = Some(UiAction::Cancel(friend.id.clone()));
            }
        }
    }

    // Friends section header.
    let header_rect = Rect::from_min_size(Pos2::new(left, y), vec2(width, 30.0));
    y += 30.0;
    if header_rect.bottom() > list_rect.top() && header_rect.top() < list_rect.bottom() {
        paint_text(
            &cp,
            Pos2::new(left, header_rect.center().y),
            Align2::LEFT_CENTER,
            "Друзья",
            bold(17.0),
            INK,
            -0.2,
            f32::INFINITY,
            None,
        );
        let count_label = format!(
            "В сети: {} из {}",
            state.friends.iter().filter(|f| f.is_online()).count(),
            state.friends.len()
        );
        paint_text(
            &cp,
            Pos2::new(left + width, header_rect.center().y),
            Align2::RIGHT_CENTER,
            &count_label,
            text(12.4),
            MUTED,
            0.02,
            f32::INFINITY,
            None,
        );
    }

    if state.friends.is_empty() {
        let empty_h = if !loaded { 120.0 } else { 152.0 };
        if let Some(row) = draw_row(empty_h, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            if !loaded {
                icons::spinner(
                    &cp,
                    Pos2::new(row.center().x, row.top() + 42.0),
                    10.0,
                    2.2,
                    app.time * 260.0,
                    WHITE,
                );
                paint_text(
                    &cp,
                    Pos2::new(row.center().x, row.top() + 74.0),
                    Align2::CENTER_CENTER,
                    "Загрузка друзей из TheButcherID…",
                    medium(13.5),
                    MUTED,
                    0.02,
                    row.width() - 40.0,
                    None,
                );
            } else {
                paint_text(
                    &cp,
                    Pos2::new(row.center().x, row.top() + 54.0),
                    Align2::CENTER_CENTER,
                    "Пока нет друзей",
                    bold(17.0),
                    INK,
                    -0.2,
                    row.width() - 60.0,
                    None,
                );
                paint_text(
                    &cp,
                    Pos2::new(row.center().x, row.top() + 86.0),
                    Align2::CENTER_CENTER,
                    "Добавьте друга по нику TheButcherID — список синхронизируется с сайтом и другими устройствами.",
                    text(13.0),
                    MUTED,
                    0.02,
                    row.width() - 180.0,
                    Some(19.0),
                );
            }
        }
    }

    for friend in &state.friends {
        if let Some(row) = draw_row(72.0, &mut y) {
            fx::card(&cp, row, 16.0, CARD);
            let center = Pos2::new(row.left() + 38.0, row.center().y);
            draw_avatar(&cp, center, 22.0, friend);
            let dot_color = if friend.is_online() {
                if friend.is_hosting_relay() {
                    GREEN
                } else {
                    Color32::from_rgb(167, 232, 190)
                }
            } else {
                Color32::from_rgb(96, 96, 104)
            };
            cp.circle_filled(center + vec2(16.0, 16.0), 6.0, CARD);
            icons::status_dot(
                &cp,
                center + vec2(16.0, 16.0),
                4.2,
                dot_color,
                app.time,
                1.0,
                false,
                0.0,
            );

            let name_x = row.left() + 74.0;
            let name = friend.display_name();
            let name_w = paint_text(
                &cp,
                Pos2::new(name_x, row.top() + 24.0),
                Align2::LEFT_CENTER,
                &name,
                medium(14.6),
                INK,
                0.0,
                240.0,
                None,
            )
            .width();
            let handle = friend.handle();
            if !handle.is_empty() {
                paint_text(
                    &cp,
                    Pos2::new(name_x + name_w + 10.0, row.top() + 24.0),
                    Align2::LEFT_CENTER,
                    &handle,
                    text(12.3),
                    MUTED,
                    0.01,
                    180.0,
                    None,
                );
            }

            let outgoing_play = state.outgoing_play_invite(&friend.id);
            let in_session = play_sessions.iter().any(|f| f.id == friend.id);
            let status = if friend.is_online() {
                if friend.is_hosting_relay() {
                    format!(
                        "{} · код {} · {} / 20",
                        friend.status_title(),
                        friend.join_code.trim(),
                        friend.lobby_count.max(1)
                    )
                } else if outgoing_play {
                    format!("Приглашение отправлено · {}", friend.status_detail())
                } else if in_session {
                    "Вы играете вместе".to_owned()
                } else {
                    format!("{} · {}", friend.status_title(), friend.status_detail())
                }
            } else {
                "Не в сети".to_owned()
            };
            let text_max_w = (row.width() - 74.0 - 26.0 - 310.0).max(160.0);
            paint_text(
                &cp,
                Pos2::new(name_x, row.top() + 49.0),
                Align2::LEFT_CENTER,
                &status,
                text(12.4),
                if friend.is_online() { MUTED } else { DIM },
                0.01,
                text_max_w,
                None,
            );

            let remove_rect = Rect::from_center_size(
                Pos2::new(row.right() - 20.0 - 37.0, row.center().y),
                vec2(74.0, 32.0),
            );
            if action_button(
                ui,
                remove_rect,
                "Удалить",
                false,
                !busy,
                &format!("friend_remove_{}", friend.id),
            ) {
                action = Some(UiAction::Remove(friend.id.clone()));
            }

            let mut right_edge = remove_rect.left() - 8.0;
            if friend.is_hosting_relay() {
                let join_rect = Rect::from_min_size(
                    Pos2::new(right_edge - 156.0, row.center().y - 16.0),
                    vec2(156.0, 32.0),
                );
                if action_button(
                    ui,
                    join_rect,
                    "Присоединиться",
                    true,
                    !busy,
                    &format!("friend_join_{}", friend.id),
                ) {
                    action = Some(UiAction::JoinFriend(friend.id.clone()));
                }
                right_edge = join_rect.left() - 8.0;
            } else if friend.is_online() {
                if outgoing_play {
                    let cancel_rect = Rect::from_min_size(
                        Pos2::new(right_edge - 156.0, row.center().y - 16.0),
                        vec2(156.0, 32.0),
                    );
                    if action_button(
                        ui,
                        cancel_rect,
                        "Отменить приглашение",
                        false,
                        !busy,
                        &format!("friend_play_cancel_{}", friend.id),
                    ) {
                        action = Some(UiAction::PlayCancel(friend.id.clone()));
                    }
                } else if in_session {
                    let end_rect = Rect::from_min_size(
                        Pos2::new(right_edge - 134.0, row.center().y - 16.0),
                        vec2(134.0, 32.0),
                    );
                    if action_button(
                        ui,
                        end_rect,
                        "Завершить игру",
                        false,
                        !busy,
                        &format!("friend_play_end_{}", friend.id),
                    ) {
                        action = Some(UiAction::PlayEnd(friend.id.clone()));
                    }
                } else {
                    let play_rect = Rect::from_min_size(
                        Pos2::new(right_edge - 156.0, row.center().y - 16.0),
                        vec2(156.0, 32.0),
                    );
                    if action_button(
                        ui,
                        play_rect,
                        "Играть вместе",
                        true,
                        !busy,
                        &format!("friend_play_{}", friend.id),
                    ) {
                        action = Some(UiAction::PlayInvite(friend.id.clone()));
                    }
                }
            } else if in_session {
                let end_rect = Rect::from_min_size(
                    Pos2::new(right_edge - 134.0, row.center().y - 16.0),
                    vec2(134.0, 32.0),
                );
                if action_button(
                    ui,
                    end_rect,
                    "Завершить игру",
                    false,
                    !busy,
                    &format!("friend_play_end_{}", friend.id),
                ) {
                    action = Some(UiAction::PlayEnd(friend.id.clone()));
                }
            }
        }
    }

    // Slim scrollbar.
    if max_scroll > 0.5 {
        let track = Rect::from_min_max(
            Pos2::new(list_rect.right() - 6.0, list_rect.top() + 4.0),
            Pos2::new(list_rect.right() - 2.0, list_rect.bottom() - 4.0),
        );
        p.rect_filled(track, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 14));
        let view_h = list_rect.height().max(1.0);
        let thumb_h = (track.height() * (view_h / content_h.max(1.0))).clamp(28.0, track.height());
        let t = if max_scroll > 0.0 { (scroll / max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let thumb = Rect::from_min_size(
            Pos2::new(track.left(), track.top() + (track.height() - thumb_h) * t),
            vec2(track.width(), thumb_h),
        );
        p.rect_filled(thumb, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 70));
    }

    if let Some(action) = action {
        let ctx = ui.ctx().clone();
        match action {
            UiAction::Add => app.friends_add_by_nickname(&ctx),
            UiAction::Respond(id, accept) => app.friends_respond(&id, accept, &ctx),
            UiAction::Cancel(id) => app.friends_cancel(&id, &ctx),
            UiAction::Remove(id) => app.friends_remove(&id, &ctx),
            UiAction::PlayInvite(id) => app.friends_play_invite(&id, &ctx),
            UiAction::PlayRespond(id, accept) => app.friends_play_respond(&id, accept, &ctx),
            UiAction::PlayCancel(id) => app.friends_play_cancel(&id, &ctx),
            UiAction::PlayEnd(id) => app.friends_play_end(&id, &ctx),
            UiAction::JoinFriend(id) => app.friends_join_friend(&id, &ctx),
        }
        ctx.request_repaint();
    }
}
