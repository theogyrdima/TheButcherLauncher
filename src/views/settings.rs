//! Settings — path, launch arguments, post-launch behaviour, festive effects and Discord RPC.

use crate::app::*;
use crate::discord::DiscordState;
use crate::fx;
use crate::icons::{self, Icon};
use crate::settings::{self, AfterLaunch, PathCheck};
use crate::theme::*;
use crate::views::chrome;
use crate::widgets::{self, Button};
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Ui, vec2};

fn card_fill() -> Color32 {
    CARD
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    chrome::page_header(app, ui, rect, "Настройки");

    // ---- Card 1: game path (126 px) ---------------------------------------
    let c1 = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 82.0), vec2(rect.width(), 126.0));
    fx::card(&p, c1, 16.0, card_fill());
    card_label(&p, c1, Icon::Folder, "Путь к игре");

    let input_y = c1.top() + 36.0;
    let btn_w = 102.0;
    let input_h = 38.0;
    let input_w = c1.width() - 40.0 - 8.0 - btn_w - 8.0 - btn_w;
    let input_rect = Rect::from_min_size(Pos2::new(c1.left() + 20.0, input_y), vec2(input_w, input_h));
    let browse_rect = Rect::from_min_size(Pos2::new(input_rect.right() + 8.0, input_y), vec2(btn_w, input_h));
    let find_rect = Rect::from_min_size(Pos2::new(browse_rect.right() + 8.0, input_y), vec2(btn_w, input_h));

    let invalid = app.check.is_error();
    let now_time = app.time;
    let changed = {
        let resp = widgets::text_input(
            ui,
            input_rect,
            "game_path_input",
            &mut app.settings.game_path,
            r"Путь к MiStrike.exe, например D:\MiStrikeBuild\MiStrikeRelease\MiStrike.exe",
            now_time,
            invalid,
            false,
        );
        if app.focus_game_path {
            resp.request_focus();
            app.focus_game_path = false;
        }
        resp.changed()
    };
    if changed {
        app.on_settings_changed();
    }

    let browse = Button::new("browse_game", "Обзор").icon(Icon::Folder).font_size(13.5).show(ui, browse_rect, app.time);
    if browse.clicked() {
        app.pick_game_file(&ctx);
    }

    let find = Button::new("autofind_game", "Найти").icon(Icon::Search).font_size(13.5).show(ui, find_rect, app.time);
    if find.clicked() {
        let pos = find.interact_pointer_pos();
        app.auto_find_game(&ctx, pos);
    }

    let status_y = c1.top() + 96.0;
    match &app.check {
        PathCheck::Valid(file) => {
            icons::draw_icon(&p, Icon::Check, Pos2::new(c1.left() + 30.0, status_y), 13.0, GREEN);
            let modified = file
                .modified
                .map(|d| format!(" · изменён {}", d.format("%d.%m.%Y")))
                .unwrap_or_default();
            let status_line = format!("{}{}", settings::format_size(file.size_bytes), modified);
            paint_text(
                &p,
                Pos2::new(c1.left() + 43.0, status_y),
                Align2::LEFT_CENTER,
                &status_line,
                text(12.2),
                mix(GREEN, WHITE, 0.45),
                0.05,
                f32::INFINITY,
                None,
            );
        }
        other => {
            icons::draw_icon(&p, Icon::Alert, Pos2::new(c1.left() + 30.0, status_y), 14.0, ERROR);
            paint_text(&p, Pos2::new(c1.left() + 43.0, status_y), Align2::LEFT_CENTER, other.help_text(), text(12.2), ERROR, 0.05, f32::INFINITY, None);
        }
    }

    if app.settings.game_path.trim() != settings::default_game_path() {
        let label = "Сбросить путь";
        let lw = text_width(&p, label, medium(12.0), 0.05);
        let link_rect = Rect::from_min_size(
            Pos2::new(c1.right() - 20.0 - lw - 24.0, status_y - 12.0),
            vec2(lw + 24.0, 24.0),
        );
        if link_button(ui, link_rect, "reset_path_link", label).clicked() {
            let pos = ui.ctx().input(|i| i.pointer.interact_pos());
            app.reset_game_path(pos);
        }
    }

    // ---- Card 2: launch arguments (104 px) --------------------------------
    let c2 = Rect::from_min_size(Pos2::new(rect.left(), c1.bottom() + 10.0), vec2(rect.width(), 104.0));
    fx::card(&p, c2, 16.0, card_fill());
    card_label(&p, c2, Icon::Settings, "Параметры запуска");

    let args_rect = Rect::from_min_size(Pos2::new(c2.left() + 20.0, c2.top() + 36.0), vec2(c2.width() - 40.0, 38.0));
    let args_invalid = app.launch_args_error.is_some();
    let args_changed = {
        let resp = widgets::text_input(
            ui,
            args_rect,
            "launch_args_input",
            &mut app.settings.launch_args,
            "Например: -screen-fullscreen 1 -popupwindow",
            now_time,
            args_invalid,
            false,
        );
        resp.changed()
    };
    if args_changed {
        app.on_settings_changed();
    }

    let help_y = c2.top() + 88.0;
    if let Some(err) = &app.launch_args_error {
        icons::draw_icon(&p, Icon::Alert, Pos2::new(c2.left() + 29.0, help_y), 12.5, ERROR);
        paint_text(&p, Pos2::new(c2.left() + 41.0, help_y), Align2::LEFT_CENTER, err, text(11.8), ERROR, 0.05, f32::INFINITY, None);
    } else {
        paint_text(
            &p,
            Pos2::new(c2.left() + 20.0, help_y),
            Align2::LEFT_CENTER,
            "Аргументы передаются в MiStrike.exe. Оставьте поле пустым, если они не нужны.",
            text(11.8),
            DIM,
            0.05,
            f32::INFINITY,
            None,
        );
    }

    // ---- Card 3: after launch (122 px) ------------------------------------
    let c3 = Rect::from_min_size(Pos2::new(rect.left(), c2.bottom() + 10.0), vec2(rect.width(), 122.0));
    fx::card(&p, c3, 16.0, card_fill());
    card_label(&p, c3, Icon::Play, "После запуска игры");
    paint_text(
        &p,
        Pos2::new(c3.right() - 20.0, c3.top() + 22.0),
        Align2::RIGHT_CENTER,
        "Что сделать с лаунчером после старта игры",
        text(11.8),
        DIM,
        0.05,
        f32::INFINITY,
        None,
    );

    let tiles_y = c3.top() + 36.0;
    let tiles_h = 68.0;
    let gap = 10.0;
    let tile_w = (c3.width() - 40.0 - gap * 2.0) / 3.0;
    for (i, mode) in AfterLaunch::ALL.iter().enumerate() {
        let tile_rect = Rect::from_min_size(Pos2::new(c3.left() + 20.0 + i as f32 * (tile_w + gap), tiles_y), vec2(tile_w, tiles_h));
        let selected = app.settings.after_launch == *mode;
        let resp = widgets::option_tile(ui, tile_rect, &format!("after_launch_{i}"), selected, mode.title(), mode.description());
        if resp.clicked() && !selected {
            app.settings.after_launch = *mode;
            app.on_settings_changed();
        }
    }

    // ---- Card 4: festive effects + Discord + autostart (164 px, 3 cols) ---
    let c4 = Rect::from_min_size(Pos2::new(rect.left(), c3.bottom() + 10.0), vec2(rect.width(), 164.0));
    fx::card(&p, c4, 16.0, card_fill());
    let third = c4.width() / 3.0;
    let sep1 = c4.left() + third;
    let sep2 = c4.left() + third * 2.0;
    for sx in [sep1, sep2] {
        p.line_segment(
            [Pos2::new(sx, c4.top() + 14.0), Pos2::new(sx, c4.bottom() - 14.0)],
            Stroke::new(1.0_f32, with_alpha(WHITE, 14)),
        );
    }

    // Left column: snow + garland.
    let lx = c4.left() + 18.0;
    let col1_w = sep1 - lx - 14.0;
    let row_y = c4.top() + 25.0;
    icon_dot(&p, Pos2::new(lx + 8.0, row_y), WHITE, Icon::Snowflake);
    paint_text(&p, Pos2::new(lx + 26.0, row_y - 0.5), Align2::LEFT_CENTER, "Снег и гирлянда", semibold(14.0), INK, 0.05, f32::INFINITY, None);
    paint_text(
        &p,
        Pos2::new(lx, c4.top() + 44.0),
        Align2::LEFT_TOP,
        "Снег идёт с 1 ноября по 31 января включительно, гирлянда работает всегда.",
        text(11.4),
        Color32::from_rgb(160, 161, 167),
        0.05,
        col1_w,
        Some(16.2),
    );
    let cy = c4.top() + 116.0;
    icons::draw_icon(&p, Icon::Snowflake, Pos2::new(lx + 5.0, cy), 11.0, WHITE);
    paint_text(
        &p,
        Pos2::new(lx + 15.0, cy - 0.5),
        Align2::LEFT_CENTER,
        "Снег до 31 января включительно",
        medium(11.2),
        Color32::from_rgb(222, 222, 226),
        0.1,
        f32::INFINITY,
        None,
    );

    // Middle column: Discord Rich Presence.
    let mx = sep1 + 14.0;
    let col2_w = sep2 - mx - 14.0;
    icon_dot(&p, Pos2::new(mx + 8.0, row_y), if app.settings.discord_rpc { VIOLET } else { MUTED }, Icon::Discord);
    paint_text(&p, Pos2::new(mx + 26.0, row_y - 0.5), Align2::LEFT_CENTER, "Discord Rich Presence", semibold(14.0), INK, 0.05, f32::INFINITY, None);
    let sw2 = Rect::from_min_size(Pos2::new(sep2 - 14.0 - 44.0, row_y - 13.0), vec2(44.0, 26.0));
    if widgets::switch(ui, sw2, "discord_switch", app.settings.discord_rpc).clicked() {
        app.settings.discord_rpc = !app.settings.discord_rpc;
        app.on_settings_changed();
    }

    let sy = c4.top() + 62.0;
    let (col, status_label, spinner): (Color32, String, bool) = if !app.settings.discord_rpc {
        (MUTED, "Rich Presence выключен".to_owned(), false)
    } else {
        match &app.discord.state {
            DiscordState::Connected => (GREEN, "Подключено · статус виден в Discord".to_owned(), false),
            DiscordState::Connecting => (AMBER, "Подключение к Discord…".to_owned(), true),
            DiscordState::NoAppId => (MUTED, "Не подключено".to_owned(), false),
            DiscordState::NoDiscord => (AMBER, "Discord не запущен · ждём".to_owned(), false),
            DiscordState::Disabled => (MUTED, "Rich Presence выключен".to_owned(), false),
            DiscordState::Error(e) => (ERROR, format!("Ошибка Discord: {e}"), false),
        }
    };
    if spinner {
        icons::spinner(&p, Pos2::new(mx + 4.0, sy), 4.4, 1.6, app.time * 360.0, col);
    } else if matches!(app.discord.state, DiscordState::Connected) && app.settings.discord_rpc {
        icons::status_dot(&p, Pos2::new(mx + 4.0, sy), 3.0, col, app.time, 0.85, false, 0.2);
    } else {
        p.circle_filled(Pos2::new(mx + 4.0, sy), 3.0, col);
    }
    paint_text(&p, Pos2::new(mx + 15.0, sy - 0.5), Align2::LEFT_CENTER, &status_label, medium(11.4), mix(col, WHITE, 0.35), 0.05, col2_w - 16.0, None);
    paint_text(
        &p,
        Pos2::new(mx, c4.top() + 84.0),
        Align2::LEFT_TOP,
        "Application ID уже встроен. Запустите Discord — статус появится автоматически.",
        text(11.2),
        Color32::from_rgb(153, 153, 160),
        0.05,
        col2_w,
        Some(16.0),
    );

    // Right column: Windows autostart (hidden in tray).
    let rx = sep2 + 14.0;
    let col3_w = c4.right() - rx - 18.0;
    icon_dot(&p, Pos2::new(rx + 8.0, row_y), if app.settings.autostart { GREEN } else { MUTED }, Icon::Monitor);
    paint_text(&p, Pos2::new(rx + 26.0, row_y - 0.5), Align2::LEFT_CENTER, "Автозапуск", semibold(14.0), INK, 0.05, f32::INFINITY, None);
    let sw3 = Rect::from_min_size(Pos2::new(c4.right() - 18.0 - 44.0, row_y - 13.0), vec2(44.0, 26.0));
    if widgets::switch(ui, sw3, "autostart_switch", app.settings.autostart).clicked() {
        app.set_autostart(!app.settings.autostart, &ctx);
    }
    let auto_col = if app.settings.autostart { GREEN } else { MUTED };
    icons::status_dot(&p, Pos2::new(rx + 4.0, sy), 3.0, auto_col, app.time, 0.85, false, 0.2);
    paint_text(
        &p,
        Pos2::new(rx + 15.0, sy - 0.5),
        Align2::LEFT_CENTER,
        if app.settings.autostart { "Автозапуск включён" } else { "Автозапуск выключен" },
        medium(11.4),
        mix(auto_col, WHITE, 0.35),
        0.05,
        col3_w - 16.0,
        None,
    );
    paint_text(
        &p,
        Pos2::new(rx, c4.top() + 84.0),
        Align2::LEFT_TOP,
        "Скрытый запуск в трее при входе в Windows. Открыть лаунчер можно по значку в трее.",
        text(11.2),
        Color32::from_rgb(153, 153, 160),
        0.05,
        col3_w,
        Some(16.0),
    );

    // ---- Footer -----------------------------------------------------------
    let footer = Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - 48.0), vec2(212.0, 34.0));
    let reset = Button::new("reset_settings", "Сбросить настройки")
        .icon(Icon::Reset)
        .variant(widgets::ButtonVariant::Secondary)
        .font_size(13.4)
        .show(ui, footer, app.time);
    if reset.clicked() {
        let pos = reset.interact_pointer_pos();
        app.reset_settings(&ctx, pos);
    }

    let shortcut_rect = Rect::from_min_size(
        Pos2::new(footer.right() + 10.0, footer.top()),
        vec2(272.0, 34.0),
    );
    let add_desktop = Button::new("add_launcher_desktop_shortcut", "Добавить на рабочий стол")
        .icon(Icon::Monitor)
        .variant(widgets::ButtonVariant::Secondary)
        .font_size(13.4)
        .show(ui, shortcut_rect, app.time);
    if add_desktop.clicked() {
        app.create_launcher_desktop_shortcut(&ctx);
    }

    let (dot_color, save_label, text_color) = if app.save_error.is_some() {
        (ERROR, "Ошибка сохранения настроек", ERROR)
    } else if app.settings_dirty {
        (AMBER, "Сохранение…", mix(AMBER, WHITE, 0.3))
    } else {
        (GREEN, "Изменения сохраняются автоматически", Color32::from_rgb(157, 157, 164))
    };
    let font = text(11.8);
    let tw = text_width(&p, save_label, font.clone(), 0.05);
    let cy = footer.center().y;
    paint_text(&p, Pos2::new(rect.right(), cy), Align2::RIGHT_CENTER, save_label, font, text_color, 0.05, f32::INFINITY, None);
    let dot_pos = Pos2::new(rect.right() - tw - 11.0, cy);
    if app.settings_dirty && app.save_error.is_none() {
        icons::spinner(&p, dot_pos, 4.2, 1.6, app.time * 350.0, AMBER);
    } else {
        icons::status_dot(&p, dot_pos, 3.0, dot_color, app.time, 0.7, false, 0.0);
    }
}

fn card_label(p: &egui::Painter, card: Rect, icon: Icon, text: &str) {
    icons::draw_icon(p, icon, Pos2::new(card.left() + 28.0, card.top() + 22.0), 13.0, RED_BRIGHT);
    paint_text(
        p,
        Pos2::new(card.left() + 40.0, card.top() + 22.0),
        Align2::LEFT_CENTER,
        text,
        medium(12.6),
        INK_SOFT,
        0.1,
        f32::INFINITY,
        None,
    );
}

fn icon_dot(p: &egui::Painter, center: Pos2, color: Color32, icon: Icon) {
    icons::draw_icon(p, icon, center, 16.0, mix(color, WHITE, 0.25));
}

fn link_button(ui: &mut Ui, rect: Rect, id_salt: &str, label: &str) -> egui::Response {
    let ctx = ui.ctx().clone();
    let id = ui.id().with(("link", id_salt));
    let resp = ui.interact(rect, id, Sense::click());
    let h = ctx.animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
    let p = ui.painter().clone();
    p.rect_filled(rect, cr(12.0), WHITE);
    if h > 0.004 {
        p.rect_filled(rect, cr(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, (h * 52.0).round() as u8));
    }
    let dark = Color32::from_rgb(15, 15, 17);
    let g = layout(&p, label, medium(12.0), dark, 0.05, f32::INFINITY, None);
    let pos = Pos2::new(
        rect.center().x - g.size().x * 0.5,
        rect.center().y - g.size().y * 0.5 - 0.5,
    );
    p.galley(pos, g, dark);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
