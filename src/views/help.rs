//! Help — troubleshooting checklist, hotkeys and launcher files.

use crate::app::*;
use crate::fx;
use crate::icons::{self, Icon};
use crate::settings;
use crate::theme::*;
use crate::views::chrome;
use crate::widgets::{Button, ButtonVariant};
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Ui, vec2};

fn card_fill() -> Color32 {
    CARD
}

/// Height of the hotkeys card (grows with the number of rebindable actions).
pub fn hotkeys_card_height() -> f32 {
    80.0 + settings::HOTKEY_ACTIONS as f32 * 28.0
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    chrome::page_header(app, ui, rect, "Помощь");

    let top = rect.top() + 82.0;
    let height = rect.bottom() - top;

    // ---- Left: troubleshooting checklist ---------------------------------
    let left_w = 546.0;
    let left = Rect::from_min_size(Pos2::new(rect.left(), top), vec2(left_w, height));
    fx::card(&p, left, 16.0, card_fill());
    card_label(&p, left, Icon::Help, "Если игра не запускается");

    let steps: [(&str, &str); 4] = [
        (
            "Проверьте путь к игре",
            "Убедитесь, что в настройках указан именно MiStrike.exe. Лаунчер запускает игру из папки, где лежит этот файл.",
        ),
        (
            "Очистите параметры запуска",
            "Если игра закрывается сразу после старта, удалите дополнительные аргументы командной строки в настройках.",
        ),
        (
            "Запустите игру напрямую",
            "Откройте папку с игрой и запустите MiStrike.exe вручную. Если ошибка повторяется, причина в самой игре.",
        ),
        (
            "Проверьте права доступа",
            "Если игра находится в защищённой системной папке, попробуйте запустить лаунчер от имени администратора.",
        ),
    ];

    let mut sy = left.top() + 54.0;
    for (i, (title, desc)) in steps.iter().enumerate() {
        let x = left.left() + 22.0;
        let num_center = Pos2::new(x + 16.0, sy + 13.0);
        p.circle_filled(num_center, 14.0, mix(card_fill(), RED, 0.28));
        paint_text(
            &p,
            Pos2::new(num_center.x, num_center.y - 0.5),
            Align2::CENTER_CENTER,
            &format!("{:02}", i + 1),
            rounded(11.2),
            RED_BRIGHT,
            0.5,
            f32::INFINITY,
            None,
        );
        paint_text(&p, Pos2::new(x + 44.0, sy), Align2::LEFT_TOP, title, semibold(14.0), INK, 0.05, left.width() - 88.0, None);
        let galley = layout(&p, desc, text(12.3), Color32::from_rgb(162, 162, 169), 0.05, left.width() - 44.0 - 44.0, Some(18.2));
        let h = galley.size().y;
        p.galley(Pos2::new(x + 44.0, sy + 24.0), galley, Color32::TRANSPARENT);
        sy += 24.0 + h + 18.0;
    }

    // Info callout.
    let divider_y = left.bottom() - 84.0;
    let callout = Rect::from_min_size(
        Pos2::new(left.left() + 22.0, (sy + 4.0).min(divider_y - 74.0)),
        vec2(left.width() - 44.0, 64.0),
    );
    fx::card(&p, callout, 11.0, Color32::from_rgb(24, 24, 28));
    p.rect_filled(
        Rect::from_min_size(Pos2::new(callout.left() + 1.0, callout.top() + 12.0), vec2(3.0, callout.height() - 24.0)),
        cr(2.0),
        RED_BRIGHT,
    );
    icons::draw_icon(&p, Icon::Info, Pos2::new(callout.left() + 27.0, callout.center().y), 16.0, RED_BRIGHT);
    paint_text(
        &p,
        Pos2::new(callout.left() + 47.0, callout.center().y),
        Align2::LEFT_CENTER,
        "Лаунчер не изменяет файлы игры. Если MiStrike.exe запускается вручную, но не из лаунчера, проверьте путь и аргументы запуска.",
        text(11.9),
        Color32::from_rgb(181, 181, 187),
        0.05,
        callout.width() - 62.0,
        Some(17.4),
    );

    // Bottom actions.
    p.line_segment(
        [Pos2::new(left.left() + 22.0, divider_y), Pos2::new(left.right() - 22.0, divider_y)],
        Stroke::new(1.0_f32, with_alpha(WHITE, 18)),
    );
    let btn_y = left.bottom() - 64.0;
    let btn_h = 40.0;
    let go_settings = Rect::from_min_size(Pos2::new(left.left() + 22.0, btn_y), vec2(232.0, btn_h));
    let b1 = Button::new("help_to_settings", "Перейти в настройки")
        .icon(Icon::Settings)
        .variant(ButtonVariant::Primary)
        .font_size(14.2)
        .radius(20.0)
        .show(ui, go_settings, app.time);
    if b1.clicked() {
        let pos = b1.interact_pointer_pos();
        app.navigate_to(Page::Settings, &ctx, pos);
    }
    let check_rect = Rect::from_min_size(Pos2::new(go_settings.right() + 10.0, btn_y), vec2(200.0, btn_h));
    let b2 = Button::new("help_check", "Проверить файл")
        .icon(Icon::Refresh)
        .variant(ButtonVariant::Secondary)
        .font_size(14.2)
        .radius(20.0)
        .show(ui, check_rect, app.time);
    if b2.clicked() {
        let pos = b2.interact_pointer_pos();
        app.recheck_game(&ctx, pos);
    }

    // ---- Right column: hotkeys (click a keycap to rebind) ----------------
    let right_x = left.right() + 16.0;
    let right_w = rect.right() - right_x;
    let hot_h = hotkeys_card_height();
    let hot = Rect::from_min_size(Pos2::new(right_x, top), vec2(right_w, hot_h));
    fx::card(&p, hot, 16.0, card_fill());
    card_label(&p, hot, Icon::Sparkle, "Горячие клавиши");

    let mut ky = hot.top() + 40.0;
    for i in 0..settings::HOTKEY_ACTIONS {
        let cap = Rect::from_min_size(Pos2::new(hot.left() + 20.0, ky), vec2(92.0, 24.0));
        let cap_id = ui.id().with(("hotkey_cap", i));
        let cap_resp = ui.interact(cap, cap_id, Sense::click());
        let hov = ctx.animate_bool_with_time(cap_id.with("h"), cap_resp.hovered(), 0.14);
        let capturing = app.capture_hotkey == Some(i);
        let fill = if capturing { WHITE } else { Color32::from_rgb(31, 31, 36) };
        p.rect_filled(cap, cr(7.0), fill);
        if hov > 0.004 && !capturing {
            p.rect_filled(cap, cr(7.0), Color32::from_rgba_unmultiplied(0, 0, 0, (hov * 78.0).round() as u8));
        }
        let key_label = if capturing {
            "…".to_owned()
        } else {
            settings::hotkey_label(app.settings.hotkeys.get(i))
        };
        paint_text(
            &p,
            cap.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            &key_label,
            medium(11.0),
            if capturing { Color32::from_rgb(15, 15, 17) } else { INK_SOFT },
            0.25,
            f32::INFINITY,
            None,
        );
        if cap_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.capture_hotkey = if capturing { None } else { Some(i) };
        }
        paint_text(
            &p,
            Pos2::new(cap.right() + 12.0, cap.center().y + 0.5),
            Align2::LEFT_CENTER,
            settings::Hotkeys::LABELS[i],
            medium(12.2),
            INK_SOFT,
            0.03,
            hot.width() - 20.0 - 92.0 - 12.0 - 14.0,
            None,
        );
        ky += 28.0;
    }
    let hint = if app.capture_hotkey.is_some() {
        "Нажмите нужную клавишу · Esc — отмена"
    } else {
        "Нажмите на клавишу, чтобы переназначить"
    };
    paint_text(
        &p,
        Pos2::new(hot.left() + 20.0, hot.bottom() - 18.0),
        Align2::LEFT_CENTER,
        hint,
        text(10.6),
        if app.capture_hotkey.is_some() { INK_SOFT } else { DIM },
        0.03,
        f32::INFINITY,
        None,
    );

    // ---- Right column: files ---------------------------------------------
    let files = Rect::from_min_size(Pos2::new(right_x, hot.bottom() + 14.0), vec2(right_w, height - hot_h - 14.0));
    fx::card(&p, files, 16.0, card_fill());
    card_label(&p, files, Icon::Folder, "Файлы лаунчера");

    let inner_x = files.left() + 20.0;
    let inner_w = files.width() - 40.0;

    paint_text(&p, Pos2::new(inner_x, files.top() + 48.0), Align2::LEFT_CENTER, "Файл настроек", text(11.2), DIM, 0.05, f32::INFINITY, None);
    let box1 = Rect::from_min_size(Pos2::new(inner_x, files.top() + 60.0), vec2(inner_w, 38.0));
    path_box(&p, box1, &app.settings_path.display().to_string());
    let btn1 = Rect::from_min_size(Pos2::new(inner_x, files.top() + 102.0), vec2(inner_w, 38.0));
    let open_cfg = Button::new("open_settings_folder", "Открыть папку настроек")
        .icon(Icon::Folder)
        .font_size(13.4)
        .radius(19.0)
        .show(ui, btn1, app.time);
    if open_cfg.clicked() {
        let pos = open_cfg.interact_pointer_pos();
        app.open_settings_folder(&ctx, pos);
    }

    paint_text(&p, Pos2::new(inner_x, files.top() + 157.0), Align2::LEFT_CENTER, "Папка с игрой", text(11.2), DIM, 0.05, f32::INFINITY, None);
    let game_dir = settings::file_parent_display(&settings::clean_path(&app.settings.game_path));
    let box2 = Rect::from_min_size(Pos2::new(inner_x, files.top() + 169.0), vec2(inner_w, 38.0));
    path_box(&p, box2, &game_dir);
    let btn2 = Rect::from_min_size(Pos2::new(inner_x, files.top() + 211.0), vec2(inner_w, 38.0));
    let open_game = Button::new("help_open_game_folder", "Открыть папку с игрой")
        .icon(Icon::External)
        .font_size(13.4)
        .radius(19.0)
        .show(ui, btn2, app.time);
    if open_game.clicked() {
        let pos = open_game.interact_pointer_pos();
        app.open_game_folder(&ctx, pos);
    }

    let note_y = files.bottom() - 24.0;
    icons::status_dot(&p, Pos2::new(inner_x + 3.0, note_y), 2.6, GREEN, app.time, 0.7, false, 0.0);
    paint_text(
        &p,
        Pos2::new(inner_x + 13.0, note_y - 0.5),
        Align2::LEFT_CENTER,
        "Настройки сохраняются автоматически",
        text(11.0),
        DIM,
        0.05,
        inner_w - 13.0,
        None,
    );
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

fn path_box(p: &egui::Painter, rect: Rect, path: &str) {
    p.rect_filled(rect, cr(9.0), Color32::from_rgb(11, 11, 13));
    let text = ellipsize_middle(p, path, medium(11.8), rect.width() - 24.0);
    paint_text(
        p,
        Pos2::new(rect.left() + 12.0, rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        &text,
        medium(11.8),
        INK_SOFT,
        0.05,
        f32::INFINITY,
        None,
    );
}
