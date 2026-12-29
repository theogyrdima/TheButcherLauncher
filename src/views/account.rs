//! Account — sign-in through TheButcherID (Google / Telegram on the website),
//! profile and cloud progress + settings sync.
//!
//! Follows the black-and-white non-Home theme: near-black cards over the acrylic
//! backdrop, opaque white buttons with dark labels, no accent colour.

use crate::account::{self, AccountProfile, Provider, SignInPhase};
use crate::app::*;
use crate::fx;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use crate::widgets::{self, Button, ButtonVariant};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Ui, vec2};

const MAIN_CARD_H: f32 = 300.0;
const AUX_CARD_H: f32 = 224.0;
const CARD_GAP: f32 = 12.0;

fn card_fill() -> Color32 {
    Color32::from_rgb(15, 23, 33)
}

fn icon_disc_fill() -> Color32 {
    Color32::from_rgb(24, 34, 48)
}

/// Fixed card rectangles on the Account page (also used by the snow ledges).
pub fn card_rects() -> (Rect, Rect) {
    card_rects_for(main_area())
}

/// Same layout anchored to an arbitrary page rect (used during page transitions).
pub fn card_rects_for(page: Rect) -> (Rect, Rect) {
    let main = Rect::from_min_size(
        Pos2::new(page.left(), page.top() + 82.0),
        vec2(page.width(), MAIN_CARD_H),
    );
    let aux = Rect::from_min_size(
        Pos2::new(page.left(), main.bottom() + CARD_GAP),
        vec2(page.width(), AUX_CARD_H),
    );
    (main, aux)
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();

    chrome::page_header(app, ui, rect, "Аккаунт");

    let (main, aux) = card_rects_for(rect);
    fx::card(&p, main, 16.0, card_fill());
    fx::card(&p, aux, 16.0, card_fill());
    card_label(&p, main, Icon::Account, "Профиль TheButcherID");

    let signed_in = app.account.is_some() && app.sign_in.is_none();
    if app.sign_in.is_some() {
        waiting_card(app, ui, &p, main);
    } else if let Some(profile) = app.account.clone() {
        signed_in_card(app, ui, &p, main, &profile);
    } else {
        signed_out_card(app, ui, &p, main);
    }

    if signed_in {
        progress_card(app, ui, &p, aux);
    } else {
        setup_card(app, ui, &p, aux);
    }
}

// ---------------------------------------------------------------------------
// Card 2 (signed in, default tab): game progress in Firebase
// ---------------------------------------------------------------------------

fn format_sync_time(ts: i64) -> String {
    if ts <= 0 {
        return "только что".to_owned();
    }
    let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(ts as u64);
    let dt: chrono::DateTime<chrono::Local> =
        chrono::DateTime::<chrono::Utc>::from(st).with_timezone(&chrono::Local);
    dt.format("%d.%m.%Y %H:%M").to_string()
}

fn progress_card(_app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, c: Rect) {
    card_label(p, c, Icon::Refresh, "Прогресс и настройки в аккаунте");
    paint_text(
        p,
        Pos2::new(c.right() - 20.0, c.top() + 24.0),
        Align2::RIGHT_CENTER,
        "TheButcherID",
        medium(11.6),
        MUTED,
        0.08,
        f32::INFINITY,
        None,
    );

    let status_y = c.top() + 82.0;
    let icon_x = c.left() + 30.0;
    let text_x = c.left() + 46.0;
    let max_w = c.width() - 66.0;
    match &_app.progress_state {
        ProgressState::Idle => {
            icons::draw_icon(p, Icon::Info, Pos2::new(icon_x, status_y), 14.0, MUTED);
            paint_text(
                p,
                Pos2::new(text_x, status_y - 0.5),
                Align2::LEFT_CENTER,
                "Прогресс ещё не синхронизирован",
                medium(13.0),
                INK_SOFT,
                0.04,
                max_w,
                None,
            );
        }
        ProgressState::Busy(op) => {
            icons::spinner(p, Pos2::new(icon_x, status_y), 5.0, 1.8, _app.time * 320.0, WHITE);
            let label = match op {
                ProgressOp::AutoLink => "Синхронизация с TheButcherID…",
                ProgressOp::Upload => "Сохраняем прогресс в аккаунт…",
            };
            paint_text(
                p,
                Pos2::new(text_x, status_y - 0.5),
                Align2::LEFT_CENTER,
                label,
                medium(13.0),
                INK,
                0.04,
                max_w,
                None,
            );
        }
        ProgressState::Synced { at, kind } => {
            let text = match kind {
                SyncDisplay::Uploaded => {
                    format!("Прогресс сохранён в аккаунт · {}", format_sync_time(*at))
                }
                SyncDisplay::Downloaded => {
                    format!("Прогресс загружен из аккаунта · {}", format_sync_time(*at))
                }
                SyncDisplay::InSync => {
                    format!("Прогресс синхронизирован · {}", format_sync_time(*at))
                }
            };
            icons::draw_icon(p, Icon::Check, Pos2::new(icon_x, status_y), 14.0, GREEN);
            paint_text(
                p,
                Pos2::new(text_x, status_y - 0.5),
                Align2::LEFT_CENTER,
                &text,
                medium(13.0),
                mix(GREEN, WHITE, 0.45),
                0.04,
                max_w,
                None,
            );
        }
        ProgressState::Error(err) => {
            icons::draw_icon(p, Icon::Alert, Pos2::new(icon_x, status_y), 14.0, ERROR);
            let msg = ellipsize_end(p, err, medium(12.4), max_w);
            paint_text(
                p,
                Pos2::new(text_x, status_y - 0.5),
                Align2::LEFT_CENTER,
                &msg,
                medium(12.4),
                ERROR,
                0.04,
                f32::INFINITY,
                None,
            );
        }
    }

    paint_text(
        p,
        Pos2::new(c.left() + 24.0, c.top() + 112.0),
        Align2::LEFT_TOP,
        "Прогресс MiStrike и переносимые настройки лаунчера хранятся в вашем аккаунте TheButcherID. Синхронизация идёт сама: при входе, при открытии этого раздела и после выхода из игры лаунчер сам определяет, что загрузить, а что сохранить.",
        text(11.8),
        Color32::from_rgb(153, 168, 186),
        0.04,
        c.width() - 48.0,
        Some(17.5),
    );

    icons::draw_icon(p, Icon::Info, Pos2::new(icon_x, c.bottom() - 24.0), 13.0, DIM);
    paint_text(
        p,
        Pos2::new(c.left() + 44.0, c.bottom() - 24.5),
        Align2::LEFT_CENTER,
        "Аватар, имя и @username подтягиваются из профиля TheButcherID.",
        text(11.2),
        DIM,
        0.04,
        max_w,
        None,
    );
}

// ---------------------------------------------------------------------------
// Card 1: signed out
// ---------------------------------------------------------------------------

fn signed_out_card(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, c: Rect) {
    let ctx = ui.ctx().clone();
    let left = c.left() + 30.0;

    paint_text(
        p,
        Pos2::new(left, c.top() + 64.0),
        Align2::LEFT_TOP,
        "Войдите в TheButcherID",
        bold(26.0),
        INK,
        -0.4,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(left, c.top() + 108.0),
        Align2::LEFT_TOP,
        "Откроется браузер TheButcherID. Войдите через Google или Telegram и разрешите доступ — профиль, настройки и прогресс появятся в лаунчере.",
        text(13.2),
        Color32::from_rgb(160, 175, 193),
        0.05,
        500.0,
        Some(19.5),
    );

    let btn_y = c.top() + 174.0;
    let btn_h = 46.0;
    let login_rect = Rect::from_min_size(Pos2::new(left, btn_y), vec2(306.0, btn_h));

    let login = Button::new("account_thebutcherid", "Войти через TheButcherID")
        .icon(Icon::Snowflake)
        .variant(ButtonVariant::Primary)
        .font_size(14.2)
        .radius(23.0)
        .show(ui, login_rect, app.time);
    if login.clicked() {
        app.start_thebutcher_sign_in(&ctx);
    }

    // Status line under the buttons: last error or a short hint.
    let status_y = c.top() + 248.0;
    if let Some(err) = &app.account_error {
        let msg = ellipsize_end(p, err, medium(12.0), 640.0);
        icons::draw_icon(p, Icon::Alert, Pos2::new(left + 8.0, status_y), 14.0, ERROR);
        paint_text(
            p,
            Pos2::new(left + 22.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            &msg,
            medium(12.0),
            ERROR,
            0.05,
            f32::INFINITY,
            None,
        );
    } else {
        icons::draw_icon(p, Icon::Info, Pos2::new(left + 8.0, status_y), 14.0, MUTED);
        paint_text(
            p,
            Pos2::new(left + 22.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            "Откроется браузер: войдите через Google или Telegram и вернитесь в лаунчер.",
            text(12.0),
            MUTED,
            0.05,
            f32::INFINITY,
            None,
        );
    }

    // Right-hand illustration: account disc with the two providers.
    let center = Pos2::new(c.right() - 124.0, c.top() + 158.0);
    p.circle_filled(center, 64.0, icon_disc_fill());
    icons::draw_icon(p, Icon::Account, center + vec2(0.0, -1.0), 52.0, INK_SOFT);

    let badge_y = center.y + 54.0;
    let google_badge = Pos2::new(center.x - 34.0, badge_y);
    p.circle_filled(google_badge, 20.0, card_fill());
    p.circle_filled(google_badge, 18.0, WHITE);
    icons::draw_icon(p, Icon::Google, google_badge, 19.0, Color32::from_rgb(13, 22, 33));
    let tg_badge = Pos2::new(center.x + 34.0, badge_y);
    p.circle_filled(tg_badge, 20.0, card_fill());
    p.circle_filled(tg_badge, 18.0, WHITE);
    icons::draw_icon(p, Icon::Telegram, tg_badge, 19.0, Color32::from_rgb(13, 22, 33));
}

// ---------------------------------------------------------------------------
// Card 1: waiting for the browser / exchanging the code
// ---------------------------------------------------------------------------

fn waiting_card(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, c: Rect) {
    let Some(task) = app.sign_in.as_ref() else {
        return;
    };
    let provider = task.provider;
    let phase = task.phase;
    let left = c.left() + 30.0;

    let title = match phase {
        SignInPhase::Waiting => format!("Вход через {}", provider.title()),
        SignInPhase::Exchanging => "Завершаем вход…".to_owned(),
    };
    paint_text(
        p,
        Pos2::new(left, c.top() + 64.0),
        Align2::LEFT_TOP,
        &title,
        bold(26.0),
        INK,
        -0.4,
        f32::INFINITY,
        None,
    );

    let desc = match phase {
        SignInPhase::Waiting => {
            if provider == Provider::TheButcherId {
                "Открыли браузер? Войдите через Google или Telegram на сайте TheButcherID и подтвердите доступ — вход завершится автоматически.".to_owned()
            } else {
                format!(
                    "Открыли браузер? Подтвердите вход через {} и вернитесь в лаунчер — вход завершится автоматически.",
                    provider.title()
                )
            }
        }
        SignInPhase::Exchanging => {
            "Проверяем ответ TheButcherID и загружаем профиль. Это займёт пару секунд.".to_owned()
        }
    };
    paint_text(
        p,
        Pos2::new(left, c.top() + 108.0),
        Align2::LEFT_TOP,
        &desc,
        text(13.2),
        Color32::from_rgb(160, 175, 193),
        0.05,
        520.0,
        Some(19.5),
    );

    let btn_y = c.top() + 190.0;
    let btn_h = 44.0;
    let reopen_rect = Rect::from_min_size(Pos2::new(left, btn_y), vec2(222.0, btn_h));
    let cancel_rect = Rect::from_min_size(Pos2::new(left + 234.0, btn_y), vec2(150.0, btn_h));

    let reopen = Button::new("account_reopen_browser", "Открыть браузер снова")
        .icon(Icon::External)
        .variant(ButtonVariant::Secondary)
        .font_size(13.6)
        .radius(22.0)
        .show(ui, reopen_rect, app.time);
    if reopen.clicked() {
        app.reopen_sign_in_browser();
    }

    let cancel = Button::new("account_cancel_sign_in", "Отменить")
        .icon(Icon::Close)
        .variant(ButtonVariant::Secondary)
        .font_size(13.6)
        .radius(22.0)
        .show(ui, cancel_rect, app.time);
    if cancel.clicked() {
        app.cancel_account_sign_in();
    }

    let status_y = c.top() + 258.0;
    if let Some(err) = &app.account_error {
        let msg = ellipsize_end(p, err, medium(12.0), 640.0);
        icons::draw_icon(p, Icon::Alert, Pos2::new(left + 8.0, status_y), 14.0, ERROR);
        paint_text(
            p,
            Pos2::new(left + 22.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            &msg,
            medium(12.0),
            ERROR,
            0.05,
            f32::INFINITY,
            None,
        );
    } else {
        icons::spinner(p, Pos2::new(left + 8.0, status_y), 4.4, 1.6, app.time * 320.0, MUTED);
        paint_text(
            p,
            Pos2::new(left + 22.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            match phase {
                SignInPhase::Waiting => "Ожидаем подтверждение в браузере…",
                SignInPhase::Exchanging => "Обмениваем код на профиль…",
            },
            text(12.0),
            MUTED,
            0.05,
            f32::INFINITY,
            None,
        );
    }

    // Right-hand visual: provider glyph inside a rotating spinner arc.
    let center = Pos2::new(c.right() - 124.0, c.top() + 162.0);
    p.circle_filled(center, 64.0, icon_disc_fill());
    let provider_icon = provider_icon(provider);
    icons::draw_icon(p, provider_icon, center + vec2(0.0, 0.0), 48.0, INK_SOFT);
    let speed = match phase {
        SignInPhase::Waiting => 200.0,
        SignInPhase::Exchanging => 420.0,
    };
    icons::spinner(p, center, 76.0, 2.8, app.time * speed, WHITE);
}

// ---------------------------------------------------------------------------
// Card 1: signed in profile
// ---------------------------------------------------------------------------

fn signed_in_card(
    app: &mut LauncherApp,
    ui: &mut Ui,
    p: &egui::Painter,
    c: Rect,
    profile: &AccountProfile,
) {
    let left = c.left() + 30.0;

    // Avatar photo from TheButcherID (Telegram profile picture); falls back to
    // the site's gradient + initials while loading or when there is no photo.
    let avatar = Pos2::new(left + 52.0, c.top() + 166.0);
    let avatar_url = profile.avatar_url.trim();
    let avatar_tex = if !avatar_url.is_empty() && app.avatar_tex_url == avatar_url {
        app.avatar_tex.clone()
    } else {
        None
    };
    draw_thebutcher_avatar(
        p,
        avatar,
        48.0,
        &profile.thebutcher_initials(),
        profile.avatar_gradient_index(),
        avatar_tex.as_ref(),
        app.avatar_tex_aspect,
    );

    let info_x = left + 122.0;
    let name = ellipsize_end(p, &profile.display_name(), bold(25.0), 470.0);
    paint_text(
        p,
        Pos2::new(info_x, c.top() + 104.0),
        Align2::LEFT_TOP,
        &name,
        bold(25.0),
        INK,
        -0.3,
        f32::INFINITY,
        None,
    );
    let handle = ellipsize_end(p, &profile.handle(), medium(13.8), 470.0);
    paint_text(
        p,
        Pos2::new(info_x, c.top() + 140.0),
        Align2::LEFT_TOP,
        &handle,
        medium(13.8),
        INK_SOFT,
        0.05,
        f32::INFINITY,
        None,
    );

    let provider_icon = provider_icon(profile.provider);
    let linked = profile.linked_provider_titles();
    let meta_line = if profile.provider == Provider::TheButcherId && !linked.is_empty() {
        format!(
            "TheButcherID · {} · {}",
            linked.join(", "),
            profile.signed_in_date()
        )
    } else {
        format!(
            "Вход через {} · {}",
            profile.provider.title(),
            profile.signed_in_date()
        )
    };
    let meta_y = c.top() + 170.0;
    icons::draw_icon(p, provider_icon, Pos2::new(info_x + 7.0, meta_y), 15.0, MUTED);
    paint_text(
        p,
        Pos2::new(info_x + 22.0, meta_y - 0.5),
        Align2::LEFT_CENTER,
        &meta_line,
        text(12.2),
        MUTED,
        0.05,
        f32::INFINITY,
        None,
    );

    let id_line = ellipsize_end(p, &format!("ID {}", profile.id), text(11.6), 470.0);
    paint_text(
        p,
        Pos2::new(info_x, c.top() + 190.0),
        Align2::LEFT_TOP,
        &id_line,
        text(11.6),
        DIM,
        0.05,
        f32::INFINITY,
        None,
    );

    let out_rect = Rect::from_min_size(Pos2::new(info_x, c.top() + 222.0), vec2(168.0, 42.0));
    let out = Button::new("account_sign_out", "Выйти")
        .icon(Icon::LogOut)
        .variant(ButtonVariant::Secondary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, out_rect, app.time);
    if out.clicked() {
        app.sign_out_account();
    }

    let edit_rect = Rect::from_min_size(Pos2::new(out_rect.right() + 10.0, c.top() + 222.0), vec2(236.0, 42.0));
    let edit = Button::new("account_edit_profile", "Редактировать профиль")
        .icon(Icon::External)
        .variant(ButtonVariant::Secondary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, edit_rect, app.time);
    if edit.clicked() {
        app.open_profile_editor();
    }

    // Right-hand visual: provider glyph with a verified badge.
    let center = Pos2::new(c.right() - 124.0, c.top() + 158.0);
    p.circle_filled(center, 64.0, icon_disc_fill());
    icons::draw_icon(p, provider_icon, center, 50.0, INK_SOFT);
    let badge = Pos2::new(center.x + 42.0, center.y + 42.0);
    p.circle_filled(badge, 20.0, card_fill());
    p.circle_filled(badge, 17.5, WHITE);
    icons::draw_icon(p, Icon::Check, badge, 16.0, Color32::from_rgb(13, 22, 33));
}

// ---------------------------------------------------------------------------
// Card 2: how TheButcherID sign-in and cloud sync work
// ---------------------------------------------------------------------------

fn setup_card(_app: &mut LauncherApp, _ui: &mut Ui, p: &egui::Painter, c: Rect) {
    card_label(p, c, Icon::Info, "TheButcherID");
    let steps = [
        (
            "Единый вход",
            "Нажмите «Войти через TheButcherID» — откроется браузер.",
        ),
        (
            "Google или Telegram",
            "Войдите удобным способом и разрешите доступ лаунчеру.",
        ),
        (
            "Облако аккаунта",
            "Настройки, прогресс и настройки игр сохраняются в TheButcherID.",
        ),
    ];
    let mut y = c.top() + 62.0;
    for (index, (title, description)) in steps.iter().enumerate() {
        let badge = Pos2::new(c.left() + 36.0, y);
        p.circle_filled(badge, 11.0, icon_disc_fill());
        paint_text(
            p,
            badge + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            &(index + 1).to_string(),
            medium(10.5),
            INK,
            0.0,
            f32::INFINITY,
            None,
        );
        paint_text(
            p,
            Pos2::new(c.left() + 56.0, y - 8.0),
            Align2::LEFT_CENTER,
            title,
            medium(13.0),
            INK,
            0.04,
            c.width() - 80.0,
            None,
        );
        paint_text(
            p,
            Pos2::new(c.left() + 56.0, y + 9.0),
            Align2::LEFT_CENTER,
            description,
            text(11.6),
            MUTED,
            0.04,
            c.width() - 80.0,
            None,
        );
        y += 48.0;
    }
    let server_line = format!("Сервер: {}", account::thebutcherid_base_url());
    paint_text(
        p,
        Pos2::new(c.left() + 24.0, c.bottom() - 22.0),
        Align2::LEFT_CENTER,
        &ellipsize_end(p, &server_line, text(11.2), c.width() - 48.0),
        text(11.2),
        DIM,
        0.04,
        f32::INFINITY,
        None,
    );
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn card_label(p: &egui::Painter, card: Rect, icon: Icon, text: &str) {
    icons::draw_icon(p, icon, Pos2::new(card.left() + 28.0, card.top() + 24.0), 13.0, RED_BRIGHT);
    paint_text(
        p,
        Pos2::new(card.left() + 40.0, card.top() + 24.0),
        Align2::LEFT_CENTER,
        text,
        medium(12.6),
        INK_SOFT,
        0.1,
        f32::INFINITY,
        None,
    );
}

/// TheButcherID gradient palette (`.avatar-g0` … `.avatar-g5` on the website).
const AVATAR_GRADIENTS: [([u8; 3], [u8; 3]); 6] = [
    ([0xf9, 0x96, 0x66], [0xe5, 0x32, 0x3b]),
    ([0x64, 0xd2, 0xff], [0x0a, 0x6c, 0xff]),
    ([0xc0, 0x84, 0xfc], [0x5e, 0x5c, 0xe6]),
    ([0x34, 0xd3, 0x99], [0x0a, 0x8f, 0x8a]),
    ([0xff, 0xc8, 0x57], [0xff, 0x7a, 0x00]),
    ([0xff, 0x6b, 0x9d], [0xb5, 0x17, 0x6b]),
];

fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2]))
}

/// Draws the TheButcherID avatar: a circular 135° gradient with white initials.
fn draw_thebutcher_avatar(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    initials: &str,
    gradient: usize,
    image: Option<&egui::TextureHandle>,
    aspect: f32,
) {
    use eframe::egui::epaint::{Mesh, Vertex};
    let segments = 56u32;

    if let Some(tex) = image {
        // Circular crop of the photo (CSS `object-fit: cover; border-radius: 50%`).
        let mut mesh = Mesh::default();
        mesh.texture_id = tex.id();
        mesh.vertices.push(Vertex {
            pos: center,
            uv: Pos2::new(0.5, 0.5),
            color: WHITE,
        });
        let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 1.0 };
        let (sx, sy) = if aspect >= 1.0 {
            (1.0 / aspect, 1.0)
        } else {
            (1.0, aspect)
        };
        for i in 0..=segments {
            let angle = std::f32::consts::TAU * i as f32 / segments as f32;
            let (sin, cos) = angle.sin_cos();
            let pos = center + vec2(cos, sin) * radius;
            mesh.vertices.push(Vertex {
                pos,
                uv: Pos2::new(0.5 + cos * 0.5 * sx, 0.5 + sin * 0.5 * sy),
                color: WHITE,
            });
        }
        for i in 0..segments {
            mesh.indices.push(0);
            mesh.indices.push(i + 1);
            mesh.indices.push(i + 2);
        }
        p.add(egui::Shape::mesh(mesh));
        return;
    }

    let (c1, c2) = AVATAR_GRADIENTS[gradient % AVATAR_GRADIENTS.len()];
    let mut mesh = Mesh::default();
    // Center vertex (mid colour) + fan around the circumference.
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: mix_rgb(c1, c2, 0.5),
    });
    for i in 0..=segments {
        let angle = std::f32::consts::TAU * i as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        let pos = center + vec2(cos, sin) * radius;
        // CSS linear-gradient(135deg, c1, c2): project onto (1, 1)/sqrt(2).
        let t = 0.5 + (cos + sin) * 0.5 / std::f32::consts::SQRT_2;
        mesh.vertices.push(Vertex {
            pos,
            uv: Pos2::ZERO,
            color: mix_rgb(c1, c2, t),
        });
    }
    for i in 0..segments {
        mesh.indices.push(0);
        mesh.indices.push(i + 1);
        mesh.indices.push(i + 2);
    }
    p.add(egui::Shape::mesh(mesh));
    paint_text(
        p,
        center + vec2(0.0, -1.0),
        Align2::CENTER_CENTER,
        initials,
        bold((radius * 0.74).max(12.0)),
        WHITE,
        0.4,
        f32::INFINITY,
        None,
    );
}

fn provider_icon(provider: Provider) -> Icon {
    match provider {
        Provider::Google => Icon::Google,
        Provider::Telegram => Icon::Telegram,
        Provider::TheButcherId => Icon::Snowflake,
    }
}
