//! Home screen: full-height winter hero for MiStrike.

use crate::app::*;
use crate::fx::{clamp01, ease_out_cubic};
use crate::icons::{self, Icon};
use crate::settings;
use crate::theme::*;
use crate::views::chrome;
use crate::views::friends::{draw_avatar_for, ellipsize_chars};
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

const DARK: Color32 = Color32::from_rgb(15, 15, 17);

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
    let downloading = app.download.is_some();
    let update_ready = valid && app.available_update.is_some();

    let x = hero.left() + HERO_PAD_X;
    let top = hero.top();

    // Tag pill: MiStrike's raspberry accent (#BD1252) when idle and ready;
    // semantic colours while launching, running or misconfigured.
    let (tag_text, tag_fill): (&str, Color32) = match state {
        UiLaunchState::Starting => ("Запуск игры", Color32::from_rgb(178, 110, 22)),
        UiLaunchState::Running => ("Игра запущена", Color32::from_rgb(22, 128, 88)),
        UiLaunchState::Idle => {
            if update_ready {
                ("Доступно обновление", GAME_ACCENT)
            } else if valid {
                ("Продолжить игру", GAME_ACCENT)
            } else {
                ("Игра не установлена", Color32::from_rgb(148, 38, 54))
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
                if let Some(manifest) = &app.available_update {
                    let local = crate::game_update::installed_version();
                    let current = if local.is_empty() {
                        "неизвестна".to_owned()
                    } else {
                        local
                    };
                    (
                        format!(
                            "Доступно обновление MiStrike {}.\nНажмите «Обновить», чтобы установить его.",
                            manifest.clean_version()
                        ),
                        format!("Текущая версия: {current} · новая: {}", manifest.clean_version()),
                    )
                } else {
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
                }
            } else {
                (
                    "Локальная сборка не найдена.\nНажмите «Установить игру» и выберите папку для установки.".to_owned(),
                    "Игра не установлена".to_owned(),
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
        Color32::from_rgb(214, 215, 220),
        0.08,
        440.0,
        Some(21.0),
    );
    let meta_line = match app.wallet.as_ref() {
        Some(wallet) if app.account.is_some() => format!(
            "{meta_line}  ·  MiBucks: {}",
            crate::wallet::format_coins(wallet.coins)
        ),
        _ => meta_line,
    };
    paint_text(
        &p,
        Pos2::new(x, top + HERO_META_Y),
        Align2::LEFT_TOP,
        &meta_line,
        medium(11.6),
        Color32::from_rgb(180, 183, 190),
        0.25,
        f32::INFINITY,
        None,
    );

    // Primary solid white pill button.
    let btn = hero_primary_button_rect();
    let btn = Rect::from_min_size(Pos2::new(x, top + HERO_CTA_Y), btn.size());
    let btn_id = ui.id().with("hero_primary_btn");
    let active = state == UiLaunchState::Idle && !downloading;
    let btn_resp = ui.interact(btn, btn_id, if active { Sense::click() } else { Sense::hover() });
    let hover_t = ctx.animate_bool_with_time(btn_id.with("hov"), active && btn_resp.hovered(), 0.16);
    let press_t = ctx.animate_bool_with_time(btn_id.with("down"), active && btn_resp.is_pointer_button_down_on(), 0.08);
    let br = btn.shrink(press_t * 1.4);

    // The launch button carries the MiStrike accent (#BD1252) with white content.
    // Hovering darkens any button with a translucent dark overlay.
    if downloading {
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
        let label = if app
            .download
            .as_ref()
            .map(|d| d.phase == DownloadPhase::Extracting)
            .unwrap_or(false)
        {
            "Установка…"
        } else {
            "Загрузка…"
        };
        paint_text(
            &p,
            Pos2::new(r.left() + 48.0, r.center().y - 0.5),
            Align2::LEFT_CENTER,
            label,
            semibold(14.6),
            WHITE,
            0.1,
            f32::INFINITY,
            None,
        );
    } else if active {
        p.rect_filled(br, cr(22.0), GAME_ACCENT);
        if hover_t > 0.004 {
            p.rect_filled(br, cr(22.0), Color32::from_rgba_unmultiplied(0, 0, 0, (hover_t * 40.0).round() as u8));
        }
        let (label, icon) = if !valid {
            ("Установить игру", Icon::Download)
        } else if update_ready {
            ("Обновить", Icon::Refresh)
        } else {
            ("Запустить", Icon::Play)
        };
        let galley = layout(&p, label, semibold(14.6), WHITE, 0.1, f32::INFINITY, None);
        let content_w = 14.0 + 7.0 + galley.size().x;
        let cx = br.center().x - content_w * 0.5;
        icons::draw_icon(&p, icon, Pos2::new(cx + 7.0, br.center().y), 14.0, WHITE);
        p.galley(Pos2::new(cx + 21.0, br.center().y - galley.size().y * 0.5 - 0.5), galley, WHITE);
        if btn_resp.clicked() {
            if valid && !update_ready {
                crate::audio::play_launch();
            }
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

    // Download / update progress panel (Google Drive or direct URL).
    if let Some(dl) = &app.download {
        let panel = Rect::from_min_size(
            Pos2::new(x, top + HERO_CTA_Y + 64.0),
            vec2(392.0, 84.0),
        );
        p.rect_filled(panel, cr(14.0), Color32::from_rgba_unmultiplied(22, 14, 21, 214));
        let ver = dl.manifest.clean_version();
        let (title, right): (String, String) = match dl.phase {
            DownloadPhase::Downloading => {
                let pct = if dl.total > 0 {
                    format!(
                        "{}%",
                        ((dl.received.min(dl.total) as f64 / dl.total as f64) * 100.0).round() as u32
                    )
                } else {
                    String::new()
                };
                (format!("Загрузка MiStrike {ver}"), pct)
            }
            DownloadPhase::Extracting => (format!("Установка MiStrike {ver}"), "Распаковка…".to_owned()),
        };
        paint_text(
            &p,
            Pos2::new(panel.left() + 16.0, panel.top() + 17.0),
            Align2::LEFT_CENTER,
            &title,
            semibold(13.2),
            WHITE,
            0.05,
            f32::INFINITY,
            None,
        );
        if !right.is_empty() {
            paint_text(
                &p,
                Pos2::new(panel.right() - 16.0, panel.top() + 17.0),
                Align2::RIGHT_CENTER,
                &right,
                medium(12.0),
                Color32::from_rgb(232, 222, 230),
                0.05,
                f32::INFINITY,
                None,
            );
        }
        let bar = Rect::from_min_size(
            Pos2::new(panel.left() + 16.0, panel.top() + 34.0),
            vec2(panel.width() - 32.0, 8.0),
        );
        p.rect_filled(bar, cr(4.0), Color32::from_rgba_unmultiplied(255, 255, 255, 34));
        if dl.phase == DownloadPhase::Downloading && dl.total == 0 {
            // Unknown size: animated sliding segment.
            let t = (app.time * 0.9) % 1.0;
            let w = bar.width() * 0.30;
            let left = bar.left() + (bar.width() + w) * t - w;
            let seg = Rect::from_min_max(
                Pos2::new(left.max(bar.left()), bar.top()),
                Pos2::new((left + w).min(bar.right()), bar.bottom()),
            );
            if seg.width() > 1.0 {
                p.rect_filled(seg, cr(4.0), WHITE);
            }
        } else {
            let frac = if dl.phase == DownloadPhase::Extracting {
                1.0
            } else {
                (dl.received as f32 / dl.total.max(1) as f32).clamp(0.0, 1.0)
            };
            if frac > 0.001 {
                let fill = Rect::from_min_size(bar.min, vec2((bar.width() * frac).max(8.0), bar.height()));
                p.rect_filled(fill, cr(4.0), WHITE);
            }
        }
        let info = match dl.phase {
            DownloadPhase::Downloading => {
                let got = dl.received as f32 / (1024.0 * 1024.0);
                let mut s = if dl.total > 0 {
                    format!(
                        "{:.1} / {:.1} МБ",
                        got,
                        dl.total as f32 / (1024.0 * 1024.0)
                    )
                } else {
                    format!("{:.1} МБ", got)
                };
                if dl.speed_bps > 1.0 {
                    s.push_str(&format!(" · {:.1} МБ/с", dl.speed_bps / (1024.0 * 1024.0)));
                }
                s
            }
            DownloadPhase::Extracting => "Распаковка файлов игры…".to_owned(),
        };
        paint_text(
            &p,
            Pos2::new(panel.left() + 16.0, panel.top() + 58.0),
            Align2::LEFT_CENTER,
            &info,
            text(11.4),
            Color32::from_rgb(206, 196, 208),
            0.04,
            f32::INFINITY,
            None,
        );
        let src_label = if dl.manifest.gdrive_file_id.trim().is_empty() {
            "Загрузка"
        } else {
            "Google Drive"
        };
        paint_text(
            &p,
            Pos2::new(panel.right() - 16.0, panel.top() + 58.0),
            Align2::RIGHT_CENTER,
            src_label,
            text(10.6),
            Color32::from_rgb(160, 150, 166),
            0.04,
            f32::INFINITY,
            None,
        );
    }

    if active {
        let _ = btn_resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    draw_squad_panel(app, ui, &p, hero);
}

// ---------------------------------------------------------------------------
// Home squad / co-op group panel
// ---------------------------------------------------------------------------

pub const SQUAD_SOLO_W: f32 = 312.0;
pub const SQUAD_SOLO_H: f32 = 68.0;
pub const SQUAD_TEAM_W: f32 = 404.0;
pub const SQUAD_TEAM_H: f32 = 132.0;

/// Home squad panel rectangle for the current team size (compact when solo).
pub fn squad_panel_rect(hero: Rect, count: usize) -> Rect {
    let (w, h) = if count <= 1 {
        (SQUAD_SOLO_W, SQUAD_SOLO_H)
    } else {
        (SQUAD_TEAM_W, SQUAD_TEAM_H)
    };
    Rect::from_min_size(
        Pos2::new(hero.left() + HERO_PAD_X, hero.bottom() - 18.0 - h),
        vec2(w, h),
    )
}

#[allow(clippy::too_many_arguments)]
fn squad_button(
    ui: &mut Ui,
    p: &egui::Painter,
    rect: Rect,
    label: &str,
    icon: Option<Icon>,
    primary: bool,
    enabled: bool,
    id_salt: &str,
) -> bool {
    let id = ui.id().with(("home_squad_btn", id_salt));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let hover = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), enabled && resp.hovered(), 0.14);
    let radius = rect.height() * 0.5;
    let (fill, text_color) = if primary {
        (
            if enabled { mix(WHITE, Color32::from_rgb(226, 226, 230), hover) } else { Color32::from_rgb(55, 55, 61) },
            if enabled { Color32::from_rgb(15, 15, 17) } else { DIM },
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, (16.0 + hover * 12.0).round() as u8),
            if enabled { mix(INK, WHITE, hover) } else { DIM },
        )
    };
    p.rect_filled(rect, cr(radius), fill);
    if !primary {
        p.rect_stroke(
            rect,
            cr(radius),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
            StrokeKind::Inside,
        );
    }
    let font = medium(11.4);
    let tw = text_width(p, label, font.clone(), 0.02);
    let iw = if icon.is_some() { 17.0 } else { 0.0 };
    let total = iw + tw;
    let sx = rect.center().x - total * 0.5;
    if let Some(ic) = icon {
        icons::draw_icon(p, ic, Pos2::new(sx + 6.0, rect.center().y), 12.5, text_color);
    }
    paint_text(
        p,
        Pos2::new(sx + iw, rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        label,
        font,
        text_color,
        0.02,
        f32::INFINITY,
        None,
    );
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

fn draw_squad_panel(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, hero: Rect) {
    if !app.is_signed_in() || app.screenshot.is_some() || app.install_dialog.is_some() {
        return;
    }
    let ctx = ui.ctx().clone();
    let team: Vec<crate::friends::FriendProfile> = app.friends.team_members().to_vec();
    let count = team.len() + 1;
    let panel = squad_panel_rect(hero, count);
    let my_name = app
        .account
        .as_ref()
        .map(|a| a.display_name().to_owned())
        .unwrap_or_else(|| "Вы".to_owned());
    let my_gradient = app
        .account
        .as_ref()
        .map(|a| a.avatar_gradient_index() as i64)
        .unwrap_or(0);
    let host = team.iter().find(|f| f.is_hosting_relay()).cloned();
    let our_hosting = app.coop.as_ref().map(|c| c.hosting_relay()).unwrap_or(false);
    let joined = app.coop.as_ref().map(|c| c.state == "joined").unwrap_or(false);

    // Soft shadow + matte glass matching the game options menu.
    p.rect_filled(
        Rect::from_min_size(panel.min + vec2(0.0, 10.0), panel.size()),
        cr(20.0),
        Color32::from_rgba_unmultiplied(0, 0, 0, 82),
    );
    p.rect_filled(panel, cr(18.0), Color32::from_rgba_unmultiplied(17, 15, 21, 222));
    p.image(
        app.menu_glass_tex.id(),
        panel,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    p.rect_stroke(
        panel,
        cr(18.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        StrokeKind::Inside,
    );

    let mut invite_clicked = false;
    let mut leave_clicked = false;
    let mut join_clicked = false;

    if team.is_empty() {
        // ---- Compact solo state: one row, small window -----------------
        let av_center = Pos2::new(panel.left() + 14.0 + 18.0, panel.center().y);
        draw_avatar_for(
            p,
            av_center,
            18.0,
            &my_name,
            my_gradient,
            Some(true),
            Color32::from_rgb(17, 15, 22),
        );
        paint_text(
            p,
            Pos2::new(av_center.x + 27.0, panel.top() + 25.0),
            Align2::LEFT_CENTER,
            "Команда",
            semibold(13.4),
            INK,
            -0.1,
            f32::INFINITY,
            None,
        );
        paint_text(
            p,
            Pos2::new(av_center.x + 27.0, panel.top() + 43.0),
            Align2::LEFT_CENTER,
            "1 человек · только вы",
            text(10.2),
            MUTED,
            0.02,
            f32::INFINITY,
            None,
        );
        let btn = Rect::from_min_size(
            Pos2::new(panel.right() - 12.0 - 136.0, panel.center().y - 16.0),
            vec2(136.0, 32.0),
        );
        if squad_button(
            ui,
            p,
            btn,
            "Играть вместе",
            Some(Icon::Gamepad),
            false,
            true,
            "solo_play",
        ) {
            invite_clicked = true;
        }
    } else {
        // ---- Team state: avatars + compact actions ----------------------
        paint_text(
            p,
            Pos2::new(panel.left() + 16.0, panel.top() + 21.0),
            Align2::LEFT_CENTER,
            "Команда",
            semibold(13.4),
            INK,
            -0.1,
            f32::INFINITY,
            None,
        );
        let title_w = text_width(p, "Команда", semibold(13.4), -0.1);
        paint_text(
            p,
            Pos2::new(panel.left() + 16.0 + title_w + 7.0, panel.top() + 21.5),
            Align2::LEFT_CENTER,
            &count.to_string(),
            medium(10.8),
            MUTED,
            0.02,
            f32::INFINITY,
            None,
        );
        let status = if our_hosting {
            app.coop
                .as_ref()
                .map(|c| format!("Лобби · {}", c.join_code.trim()))
                .unwrap_or_default()
        } else if let Some(host) = &host {
            format!("Лобби · {}", host.join_code.trim())
        } else if joined {
            "Вы в лобби".to_owned()
        } else {
            "Готово к игре".to_owned()
        };
        paint_text(
            p,
            Pos2::new(panel.right() - 16.0, panel.top() + 21.0),
            Align2::RIGHT_CENTER,
            &status,
            medium(10.4),
            if our_hosting || host.is_some() || joined {
                Color32::from_rgb(159, 240, 183)
            } else {
                MUTED
            },
            0.02,
            f32::INFINITY,
            None,
        );

        // Avatars row (self + team members).
        let members_total = count;
        let shown = members_total.min(6);
        let avail_w = panel.width() - 32.0;
        let cell_w = (avail_w / shown as f32).min(64.0);
        let start_x = panel.left() + 16.0;
        let av_y = panel.top() + 55.0;
        // Self.
        draw_avatar_for(
            p,
            Pos2::new(start_x + cell_w * 0.5, av_y),
            16.0,
            &my_name,
            my_gradient,
            Some(true),
            Color32::from_rgb(17, 15, 22),
        );
        paint_text(
            p,
            Pos2::new(start_x + cell_w * 0.5, panel.top() + 79.0),
            Align2::CENTER_CENTER,
            "Вы",
            medium(9.8),
            INK_SOFT,
            0.01,
            cell_w - 4.0,
            None,
        );
        for (idx, member) in team.iter().take(shown - 1).enumerate() {
            let cx = start_x + cell_w * (idx as f32 + 1.5);
            let online = member.online || member.presence_online;
            draw_avatar_for(
                p,
                Pos2::new(cx, av_y),
                16.0,
                &member.display_name(),
                member.avatar_gradient,
                Some(online),
                Color32::from_rgb(17, 15, 22),
            );
            if member.is_hosting_relay() {
                p.circle_stroke(
                    Pos2::new(cx, av_y),
                    18.5,
                    Stroke::new(1.5_f32, Color32::from_rgb(48, 209, 88)),
                );
            }
            paint_text(
                p,
                Pos2::new(cx, panel.top() + 79.0),
                Align2::CENTER_CENTER,
                &ellipsize_chars(&member.display_name(), 10),
                medium(9.8),
                if online { INK_SOFT } else { MUTED },
                0.01,
                cell_w - 4.0,
                None,
            );
        }

        // Footer buttons aligned right.
        let footer_y = panel.bottom() - 12.0 - 30.0;
        let mut right_x = panel.right() - 14.0;
        let leave_rect = Rect::from_min_size(Pos2::new(right_x - 78.0, footer_y), vec2(78.0, 30.0));
        if squad_button(ui, p, leave_rect, "Покинуть", None, false, true, "team_leave") {
            leave_clicked = true;
        }
        right_x -= 78.0 + 6.0;
        if let Some(host) = &host {
            if !our_hosting && !joined {
                let join_rect = Rect::from_min_size(
                    Pos2::new(right_x - 128.0, footer_y),
                    vec2(128.0, 30.0),
                );
                if squad_button(
                    ui,
                    p,
                    join_rect,
                    "Присоединиться",
                    Some(Icon::Gamepad),
                    true,
                    true,
                    &format!("team_join_{}", host.id),
                ) {
                    join_clicked = true;
                }
                right_x -= 128.0 + 6.0;
            }
        }
        let play_rect = Rect::from_min_size(Pos2::new(right_x - 132.0, footer_y), vec2(132.0, 30.0));
        if squad_button(
            ui,
            p,
            play_rect,
            "Играть вместе",
            Some(Icon::Gamepad),
            false,
            true,
            "team_play",
        ) {
            invite_clicked = true;
        }
    }

    if invite_clicked {
        app.open_play_picker(&ctx);
    } else if leave_clicked {
        app.friends_leave_team(&ctx);
    } else if join_clicked {
        if let Some(host) = &host {
            app.friends_join_friend(&host.id, &ctx);
        }
    }
}

// ---------------------------------------------------------------------------
// Install dialog ("Выбрать путь установки")
// ---------------------------------------------------------------------------

fn checkbox_row(
    ui: &mut Ui,
    p: &egui::Painter,
    left: f32,
    right: f32,
    y: f32,
    id_salt: &str,
    checked: bool,
    label: &str,
) -> bool {
    let row = Rect::from_min_size(Pos2::new(left, y), vec2(right - left, 26.0));
    let resp = ui.interact(row, ui.id().with(id_salt), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(ui.id().with((id_salt, "h")), resp.hovered(), 0.14);
    let box_r = Rect::from_min_size(Pos2::new(left, y + 4.0), vec2(18.0, 18.0));
    if checked {
        p.rect_filled(box_r, cr(5.0), WHITE);
        icons::draw_icon(p, Icon::Check, box_r.center(), 12.0, DARK);
    } else {
        p.rect_filled(box_r, cr(5.0), Color32::from_rgba_unmultiplied(255, 255, 255, 12));
        let border = mix(
            Color32::from_rgba_unmultiplied(255, 255, 255, 46),
            Color32::from_rgba_unmultiplied(255, 255, 255, 100),
            hover,
        );
        p.rect_stroke(box_r, cr(5.0), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    paint_text(
        p,
        Pos2::new(left + 28.0, row.center().y - 0.5),
        Align2::LEFT_CENTER,
        label,
        medium(12.8),
        mix(INK_SOFT, WHITE, 0.35 + hover * 0.4),
        0.02,
        f32::INFINITY,
        None,
    );
    let clicked = resp.clicked();
    let _ = resp.on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

pub fn install_dialog(app: &mut LauncherApp, ui: &mut Ui, full: Rect) {
    let Some(dialog) = app.install_dialog.as_ref() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    let mut install_dir = dialog.install_dir.clone();
    let mut desktop_shortcut = dialog.desktop_shortcut;
    let mut start_menu_shortcut = dialog.start_menu_shortcut;

    let blocker = ui.interact(
        full,
        ui.id().with("install_dialog_block"),
        Sense::click(),
    );
    p.rect_filled(
        full,
        cr(22.0),
        Color32::from_rgba_unmultiplied(8, 6, 11, 150),
    );

    let panel = Rect::from_center_size(full.center() + vec2(0.0, -4.0), vec2(560.0, 372.0));
    p.rect_filled(panel, cr(20.0), Color32::from_rgb(18, 18, 21));
    p.rect_stroke(
        panel,
        cr(20.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
        StrokeKind::Inside,
    );

    let pad = 26.0;
    let left = panel.left() + pad;
    let right = panel.right() - pad;

    paint_text(
        &p,
        Pos2::new(left, panel.top() + 24.0),
        Align2::LEFT_TOP,
        "Выбрать путь установки",
        bold(21.0),
        WHITE,
        -0.2,
        f32::INFINITY,
        None,
    );

    let close_rect = Rect::from_min_size(Pos2::new(right - 30.0, panel.top() + 18.0), vec2(30.0, 30.0));
    let close_resp = ui.interact(close_rect, ui.id().with("install_dialog_close"), Sense::click());
    let close_h = ctx.animate_bool_with_time(
        ui.id().with("install_dialog_close_h"),
        close_resp.hovered(),
        0.14,
    );
    if close_h > 0.004 {
        p.rect_filled(
            close_rect,
            cr(9.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, (close_h * 22.0).round() as u8),
        );
    }
    icons::draw_icon(&p, Icon::Close, close_rect.center(), 15.0, mix(MUTED, WHITE, close_h));
    let close_clicked = close_resp.clicked();
    let _ = close_resp.on_hover_cursor(CursorIcon::PointingHand);

    // Path field with the pre-selected folder and "Изменить".
    let path_box = Rect::from_min_size(Pos2::new(left, panel.top() + 68.0), vec2(right - left, 46.0));
    p.rect_filled(path_box, cr(12.0), Color32::from_rgb(11, 11, 13));
    p.rect_stroke(
        path_box,
        cr(12.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        StrokeKind::Inside,
    );

    let dir_text = install_dir.display().to_string();
    let drive = if dir_text.len() >= 2 && dir_text.as_bytes()[1] == b':' {
        dir_text[..2].to_uppercase()
    } else {
        String::new()
    };
    let mut text_left = path_box.left() + 14.0;
    if !drive.is_empty() {
        let badge = Rect::from_min_size(
            Pos2::new(path_box.left() + 12.0, path_box.center().y - 11.0),
            vec2(34.0, 22.0),
        );
        p.rect_filled(badge, cr(6.0), Color32::from_rgba_unmultiplied(255, 255, 255, 20));
        paint_text(
            &p,
            badge.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            &drive,
            medium(10.5),
            WHITE,
            0.04,
            f32::INFINITY,
            None,
        );
        text_left = badge.right() + 10.0;
    }

    let change_rect = Rect::from_min_size(
        Pos2::new(path_box.right() - 102.0, path_box.top() + 5.0),
        vec2(92.0, 36.0),
    );
    let change_resp = ui.interact(change_rect, ui.id().with("install_dialog_change"), Sense::click());
    let change_h = ctx.animate_bool_with_time(
        ui.id().with("install_dialog_change_h"),
        change_resp.hovered(),
        0.14,
    );
    if change_h > 0.004 {
        p.rect_filled(
            change_rect,
            cr(9.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, (change_h * 20.0).round() as u8),
        );
    }
    paint_text(
        &p,
        change_rect.center() + vec2(0.0, -0.5),
        Align2::CENTER_CENTER,
        "Изменить",
        medium(12.6),
        mix(INK_SOFT, WHITE, change_h),
        0.02,
        f32::INFINITY,
        None,
    );
    let change_clicked = change_resp.clicked();
    let _ = change_resp.on_hover_cursor(CursorIcon::PointingHand);

    let path_max = (change_rect.left() - 10.0 - text_left).max(40.0);
    let path_text = ellipsize_middle(&p, &dir_text, medium(12.8), path_max);
    paint_text(
        &p,
        Pos2::new(text_left, path_box.center().y - 0.5),
        Align2::LEFT_CENTER,
        &path_text,
        medium(12.8),
        WHITE,
        0.0,
        f32::INFINITY,
        None,
    );

    // Game files summary.
    let info = Rect::from_min_size(Pos2::new(left, path_box.bottom() + 14.0), vec2(right - left, 78.0));
    p.rect_filled(info, cr(13.0), Color32::from_rgb(22, 22, 25));
    p.rect_stroke(
        info,
        cr(13.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
        StrokeKind::Inside,
    );
    icons::draw_icon(&p, Icon::Folder, Pos2::new(info.left() + 20.0, info.top() + 22.0), 14.0, INK_SOFT);
    paint_text(
        &p,
        Pos2::new(info.left() + 36.0, info.top() + 22.0),
        Align2::LEFT_CENTER,
        "Файлы игры",
        semibold(13.2),
        WHITE,
        0.02,
        f32::INFINITY,
        None,
    );
    let right_label = match &app.latest_manifest {
        Some(m) => {
            let size = if m.size > 0 {
                settings::format_size(m.size)
            } else {
                String::new()
            };
            if size.is_empty() {
                format!("MiStrike {}", m.clean_version())
            } else {
                format!("MiStrike {} · {}", m.clean_version(), size)
            }
        }
        None => "MiStrike".to_owned(),
    };
    paint_text(
        &p,
        Pos2::new(info.right() - 16.0, info.top() + 22.0),
        Align2::RIGHT_CENTER,
        &right_label,
        medium(11.8),
        INK_SOFT,
        0.02,
        f32::INFINITY,
        None,
    );
    paint_text(
        &p,
        Pos2::new(info.left() + 36.0, info.top() + 48.0),
        Align2::LEFT_CENTER,
        "Полная сборка · загрузка с Google Drive",
        text(11.2),
        MUTED,
        0.03,
        f32::INFINITY,
        None,
    );

    // Shortcut options.
    let mut row_y = info.bottom() + 14.0;
    if checkbox_row(
        ui,
        &p,
        left,
        right,
        row_y,
        "install_dialog_cb_desktop",
        desktop_shortcut,
        "Добавить ярлык на рабочий стол",
    ) {
        desktop_shortcut = !desktop_shortcut;
    }
    row_y += 32.0;
    if checkbox_row(
        ui,
        &p,
        left,
        right,
        row_y,
        "install_dialog_cb_start",
        start_menu_shortcut,
        "Добавить ярлык в меню «Пуск»",
    ) {
        start_menu_shortcut = !start_menu_shortcut;
    }

    // Start installation button.
    let btn_w = 208.0;
    let btn_h = 44.0;
    let start_rect = Rect::from_min_size(
        Pos2::new(right - btn_w, panel.bottom() - 22.0 - btn_h),
        vec2(btn_w, btn_h),
    );
    let start_resp = ui.interact(start_rect, ui.id().with("install_dialog_start"), Sense::click());
    let start_h = ctx.animate_bool_with_time(
        ui.id().with("install_dialog_start_h"),
        start_resp.hovered(),
        0.14,
    );
    let start_press = ctx.animate_bool_with_time(
        ui.id().with("install_dialog_start_p"),
        start_resp.is_pointer_button_down_on(),
        0.07,
    );
    let r = start_rect.shrink(start_press * 1.2);
    p.rect_filled(r, cr(22.0), GAME_ACCENT);
    if start_h > 0.004 {
        p.rect_filled(
            r,
            cr(22.0),
            Color32::from_rgba_unmultiplied(0, 0, 0, (start_h * 40.0).round() as u8),
        );
    }
    paint_text(
        &p,
        Pos2::new(r.center().x, r.center().y - 0.5),
        Align2::CENTER_CENTER,
        "Начать установку",
        semibold(14.4),
        WHITE,
        0.06,
        f32::INFINITY,
        None,
    );
    let start_clicked = start_resp.clicked();
    let _ = start_resp.on_hover_cursor(CursorIcon::PointingHand);

    if let Some(d) = app.install_dialog.as_mut() {
        d.install_dir = install_dir;
        d.desktop_shortcut = desktop_shortcut;
        d.start_menu_shortcut = start_menu_shortcut;
    }
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let outside = blocker.clicked() && pointer.map(|pos| !panel.contains(pos)).unwrap_or(false);
    if close_clicked || outside {
        app.install_dialog = None;
        return;
    }
    if change_clicked {
        app.choose_install_folder(&ctx);
    } else if start_clicked {
        app.start_install(&ctx);
    }
}
