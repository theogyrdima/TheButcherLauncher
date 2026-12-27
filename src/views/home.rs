//! Home screen: full-height winter hero for MiStrike.

use crate::app::*;
use crate::fx::{clamp01, ease_out_cubic};
use crate::icons::{self, Icon};
use crate::settings;
use crate::theme::*;
use crate::views::chrome;
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, vec2};

const DARK: Color32 = Color32::from_rgb(13, 22, 33);

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let now = app.time;
    let intro = move |delay: f32| ease_out_cubic(clamp01((now - delay) / 0.55));

    chrome::page_header(app, ui, rect, "Главная");

    // The game hero fills the whole main column below the page header.
    let base_hero = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + HERO_TOP_OFFSET),
        vec2(rect.width(), rect.height() - HERO_TOP_OFFSET),
    );
    let h1 = intro(0.03);
    if h1 > 0.002 {
        let hero = base_hero.translate(vec2(0.0, (1.0 - h1) * 14.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("home_hero")
                .max_rect(hero)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.multiply_opacity(h1);
        draw_hero(app, &mut child, hero);
    }
}

// ---------------------------------------------------------------------------
// Hero
// ---------------------------------------------------------------------------

fn draw_hero(app: &mut LauncherApp, ui: &mut Ui, hero: Rect) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let state = app.launch_state();
    let valid = app.check.is_valid();

    let x = hero.left() + HERO_PAD_X;
    let top = hero.top();

    // Tag pill: MiStrike's raspberry accent (#BD1252) when idle and ready;
    // semantic colours while launching, running or misconfigured.
    let (tag_text, tag_fill): (&str, Color32) = match state {
        UiLaunchState::Starting => ("Запуск игры", Color32::from_rgb(178, 110, 22)),
        UiLaunchState::Running => ("Игра запущена", Color32::from_rgb(22, 128, 88)),
        UiLaunchState::Idle => {
            if valid {
                ("Продолжить игру", GAME_ACCENT)
            } else {
                ("Требуется настройка", Color32::from_rgb(148, 38, 54))
            }
        }
    };
    let tag_font = medium(12.4);
    let tag_tw = text_width(&p, tag_text, tag_font.clone(), 0.1);
    let tag_rect = Rect::from_min_size(Pos2::new(x, top + HERO_TAG_Y), vec2(tag_tw + 46.0, 28.0));
    app.tag_pill_rect = Some(tag_rect);
    p.rect_filled(tag_rect, cr(14.0), tag_fill);
    match state {
        UiLaunchState::Starting => {
            icons::spinner(&p, Pos2::new(tag_rect.left() + 16.0, tag_rect.center().y), 4.2, 1.5, app.time * 360.0, WHITE);
        }
        _ => {
            icons::draw_icon(&p, Icon::Gamepad, Pos2::new(tag_rect.left() + 16.0, tag_rect.center().y), 14.0, WHITE);
        }
    }
    paint_text(
        &p,
        Pos2::new(tag_rect.left() + 28.0, tag_rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        tag_text,
        tag_font,
        WHITE,
        0.1,
        f32::INFINITY,
        None,
    );

    // Title.
    paint_text(
        &p,
        Pos2::new(x - 1.0, top + HERO_TITLE_Y),
        Align2::LEFT_TOP,
        "MiStrike",
        bold(54.0),
        WHITE,
        -1.0,
        f32::INFINITY,
        None,
    );

    // Description and meta line.
    let (desc, meta_line) = match state {
        UiLaunchState::Starting => (
            "MiStrike запускается…\nПодготовка игрового окна.".to_owned(),
            "Ожидайте, идёт запуск".to_owned(),
        ),
        UiLaunchState::Running => (
            "MiStrike уже запущена.\nПриятной игры!".to_owned(),
            "Игровой процесс идёт прямо сейчас".to_owned(),
        ),
        UiLaunchState::Idle => {
            if valid {
                let file = app.check.file();
                let size = file.map(|f| settings::format_size(f.size_bytes)).unwrap_or_default();
                let modified = file
                    .and_then(|f| f.modified)
                    .map(|d| format!(" · {}", d.format("%d.%m.%Y")))
                    .unwrap_or_default();
                (
                    "Локальная сборка готова к запуску.\nОдин клик — и вы уже в игре.".to_owned(),
                    format!("Локальная сборка · {size}{modified}"),
                )
            } else {
                (
                    "Файл игры не найден по указанному пути.\nВыберите MiStrike.exe, чтобы начать.".to_owned(),
                    "Путь к игре не настроен".to_owned(),
                )
            }
        }
    };
    paint_text(
        &p,
        Pos2::new(x, top + HERO_DESC_Y),
        Align2::LEFT_TOP,
        &desc,
        text(14.0),
        Color32::from_rgb(208, 220, 233),
        0.08,
        440.0,
        Some(21.0),
    );
    paint_text(
        &p,
        Pos2::new(x, top + HERO_META_Y),
        Align2::LEFT_TOP,
        &meta_line,
        medium(11.6),
        Color32::from_rgb(172, 192, 212),
        0.25,
        f32::INFINITY,
        None,
    );

    // Primary solid white pill button.
    let btn = hero_primary_button_rect();
    let btn = Rect::from_min_size(Pos2::new(x, top + HERO_CTA_Y), btn.size());
    let btn_id = ui.id().with("hero_primary_btn");
    let active = state == UiLaunchState::Idle;
    let btn_resp = ui.interact(btn, btn_id, if active { Sense::click() } else { Sense::hover() });
    let hover_t = ctx.animate_bool_with_time(btn_id.with("hov"), active && btn_resp.hovered(), 0.16);
    let press_t = ctx.animate_bool_with_time(btn_id.with("down"), active && btn_resp.is_pointer_button_down_on(), 0.08);
    let br = btn.shrink(press_t * 1.4);

    // The launch button carries the MiStrike accent (#BD1252) with white content.
    // Hovering darkens any button with a translucent dark overlay.
    if active {
        p.rect_filled(br, cr(22.0), GAME_ACCENT);
        if hover_t > 0.004 {
            p.rect_filled(br, cr(22.0), Color32::from_rgba_unmultiplied(0, 0, 0, (hover_t * 40.0).round() as u8));
        }
        let (label, icon) = if valid { ("Запустить", Icon::Play) } else { ("Выбрать файл", Icon::Folder) };
        let galley = layout(&p, label, semibold(14.6), WHITE, 0.1, f32::INFINITY, None);
        let content_w = 14.0 + 7.0 + galley.size().x;
        let cx = br.center().x - content_w * 0.5;
        icons::draw_icon(&p, icon, Pos2::new(cx + 7.0, br.center().y), 14.0, WHITE);
        p.galley(Pos2::new(cx + 21.0, br.center().y - galley.size().y * 0.5 - 0.5), galley, WHITE);
        if btn_resp.clicked() {
            let pos = btn_resp.interact_pointer_pos();
            app.start_game(&ctx, pos);
        }
    } else if state == UiLaunchState::Starting {
        let r = btn;
        p.rect_filled(r, cr(22.0), GAME_ACCENT);
        icons::spinner(
            &p,
            Pos2::new(r.left() + 32.0, r.center().y),
            7.0,
            2.2,
            app.time * 360.0,
            WHITE,
        );
        paint_text(
            &p,
            Pos2::new(r.left() + 48.0, r.center().y - 0.5),
            Align2::LEFT_CENTER,
            "Запуск…",
            semibold(14.6),
            WHITE,
            0.1,
            f32::INFINITY,
            None,
        );
    } else {
        // Running: accent pill with live timer.
        let elapsed = app
            .running_elapsed()
            .map(|d| settings::format_duration(d.as_secs()))
            .unwrap_or_else(|| "00:00".to_owned());
        let run_rect = btn;
        p.rect_filled(run_rect, cr(22.0), GAME_ACCENT);
        icons::draw_icon(&p, Icon::Play, Pos2::new(run_rect.left() + 23.0, run_rect.center().y), 12.5, WHITE);
        paint_text(
            &p,
            Pos2::new(run_rect.left() + 35.0, run_rect.center().y - 0.5),
            Align2::LEFT_CENTER,
            "В игре",
            semibold(14.0),
            WHITE,
            0.05,
            f32::INFINITY,
            None,
        );
        paint_text(
            &p,
            Pos2::new(run_rect.right() - 18.0, run_rect.center().y - 0.5),
            Align2::RIGHT_CENTER,
            &elapsed,
            rounded(14.2),
            WHITE,
            0.4,
            f32::INFINITY,
            None,
        );
    }

    // Ellipsis / more button -> Settings (white circle, darkens on hover).
    let more_rect = Rect::from_min_size(Pos2::new(btn.right() + 10.0, btn.top()), vec2(44.0, 44.0));
    let more_id = ui.id().with("hero_more_btn");
    let more_resp = ui.interact(more_rect, more_id, Sense::click());
    let more_h = ctx.animate_bool_with_time(more_id.with("h"), more_resp.hovered(), 0.16);
    p.rect_filled(more_rect, cr(22.0), WHITE);
    if more_h > 0.004 {
        p.rect_filled(more_rect, cr(22.0), Color32::from_rgba_unmultiplied(0, 0, 0, (more_h * 48.0).round() as u8));
    }
    icons::draw_icon(&p, Icon::More, more_rect.center(), 17.0, DARK);
    if more_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        app.open_game_menu();
    }

    if active {
        let _ = btn_resp.on_hover_cursor(CursorIcon::PointingHand);
    }
}
