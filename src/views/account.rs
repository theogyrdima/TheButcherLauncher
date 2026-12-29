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
use crate::widgets::{Button, ButtonVariant};
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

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
    let signed_in = app.account.is_some() && app.sign_in.is_none();

    if signed_in {
        fx::card(&p, aux, 16.0, card_fill());
        if let Some(profile) = app.account.clone() {
            signed_in_card(app, ui, &p, main, &profile);
        }
        progress_card(app, ui, &p, aux);
    } else {
        fx::card(&p, main, 22.0, card_fill());
        fx::card(&p, aux, 16.0, card_fill());
        card_label(&p, main, Icon::Account, "Профиль TheButcherID");
        if app.sign_in.is_some() {
            waiting_card(app, ui, &p, main);
        } else {
            signed_out_card(app, ui, &p, main);
        }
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

fn progress_card(_app: &mut LauncherApp, _ui: &mut Ui, p: &egui::Painter, c: Rect) {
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

pub(crate) fn format_profile_date(profile: &AccountProfile) -> String {
    use chrono::Datelike;
    const MONTHS: [&str; 12] = [
        "января", "февраля", "марта", "апреля", "мая", "июня",
        "июля", "августа", "сентября", "октября", "ноября", "декабря",
    ];
    let parsed = if !profile.thebutcher_created_at.trim().is_empty() {
        chrono::DateTime::parse_from_rfc3339(profile.thebutcher_created_at.trim())
            .ok()
            .map(|dt| dt.with_timezone(&chrono::Local))
    } else {
        None
    };
    let dt = parsed.or_else(|| {
        let st = std::time::UNIX_EPOCH
            + std::time::Duration::from_secs(profile.signed_in_at.max(0) as u64);
        Some(chrono::DateTime::<chrono::Utc>::from(st).with_timezone(&chrono::Local))
    });
    match dt {
        Some(dt) => format!(
            "{} {} {}",
            dt.day(),
            MONTHS[(dt.month0() as usize).min(11)],
            dt.year()
        ),
        None => String::new(),
    }
}

fn signed_in_card(
    app: &mut LauncherApp,
    ui: &mut Ui,
    p: &egui::Painter,
    c: Rect,
    profile: &AccountProfile,
) {
    let ctx = ui.ctx().clone();

    // Baked TheButcherID-style background: charcoal gradient, blue/pink glows,
    // concentric circles and subtle border.
    p.image(
        app.profile_card_tex.id(),
        c,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        WHITE,
    );

    // Cursor-reactive volume: animated glare and diagonal sheen inside the card,
    // accent edge highlight, and depth parallax for all content layers.
    let hover_preview = std::env::var_os("THE_BUTCHER_CARD_HOVER_PREVIEW").is_some();
    let ptr = ctx.input(|i| i.pointer.hover_pos());
    let hovered = hover_preview || ptr.map(|pos| c.contains(pos)).unwrap_or(false);
    let hover_t = ctx.animate_bool_with_time(ui.id().with("profile_card_hover"), hovered, 0.24);
    let hover_amount = if hover_preview { 1.0 } else { hover_t };
    let pointer = if hover_preview {
        Pos2::new(c.left() + c.width() * 0.72, c.top() + c.height() * 0.30)
    } else {
        ptr.filter(|pos| c.contains(*pos)).unwrap_or(c.center())
    };
    let rel = vec2(
        ((pointer.x - c.center().x) / (c.width() * 0.5)).clamp(-1.0, 1.0),
        ((pointer.y - c.center().y) / (c.height() * 0.5)).clamp(-1.0, 1.0),
    );
    if hover_amount > 0.004 {
        paint_profile_card_overlay(p, c, 22.0, pointer, hover_amount, app.time);
        p.rect_stroke(
            c,
            cr(22.0),
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(106, 169, 255, (hover_amount * 110.0).round() as u8),
            ),
            StrokeKind::Inside,
        );
    }
    let off = rel * vec2(6.0, 4.0) * hover_amount;

    // ---- Top row: brand mark + active status ------------------------------
    let mark = Rect::from_min_size(
        Pos2::new(c.left() + 28.0 + off.x, c.top() + 22.0 + off.y),
        vec2(26.0, 26.0),
    );
    p.rect_filled(mark, cr(8.0), WHITE);
    paint_text(
        p,
        mark.center() + vec2(0.0, -1.0),
        Align2::CENTER_CENTER,
        "B",
        bold(16.0),
        Color32::from_rgb(20, 22, 28),
        -0.4,
        f32::INFINITY,
        None,
    );
    p.circle_filled(
        Pos2::new(mark.right() - 5.0, mark.top() + 5.0),
        2.1,
        Color32::from_rgb(106, 169, 255),
    );
    paint_text(
        p,
        Pos2::new(mark.right() + 9.0, mark.center().y - 0.5),
        Align2::LEFT_CENTER,
        "TheButcherID",
        semibold(14.5),
        WHITE,
        -0.02,
        f32::INFINITY,
        None,
    );

    let status_text = "Аккаунт активен";
    let status_font = medium(12.0);
    let stw = text_width(p, status_text, status_font.clone(), 0.02);
    let pill_w = 11.0 + 6.0 + 7.0 + stw + 11.0;
    let pill = Rect::from_min_size(
        Pos2::new(c.right() - 28.0 - pill_w + off.x, c.top() + 22.0 + off.y),
        vec2(pill_w, 26.0),
    );
    p.rect_filled(pill, cr(13.0), Color32::from_rgba_unmultiplied(255, 255, 255, 25));
    p.rect_stroke(
        pill,
        cr(13.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 31)),
        StrokeKind::Inside,
    );
    let dot = Pos2::new(pill.left() + 14.0, pill.center().y);
    p.circle_filled(dot, 6.0, Color32::from_rgba_unmultiplied(48, 209, 88, 50));
    p.circle_filled(dot, 3.0, Color32::from_rgb(48, 209, 88));
    paint_text(
        p,
        Pos2::new(pill.left() + 24.0, pill.center().y - 0.5),
        Align2::LEFT_CENTER,
        status_text,
        status_font,
        Color32::from_rgba_unmultiplied(255, 255, 255, 212),
        0.02,
        f32::INFINITY,
        None,
    );

    // ---- Person row: avatar + name + @username -----------------------------
    let avatar = Pos2::new(c.left() + 58.0 + off.x, c.top() + 104.0 + off.y);
    let avatar_url = profile.avatar_url.trim();
    let avatar_tex = if !avatar_url.is_empty() && app.avatar_tex_url == avatar_url {
        app.avatar_tex.clone()
    } else {
        None
    };
    draw_thebutcher_avatar(
        p,
        avatar,
        30.0,
        &profile.thebutcher_initials(),
        profile.avatar_gradient_index(),
        avatar_tex.as_ref(),
        app.avatar_tex_aspect,
    );
    p.circle_stroke(
        avatar,
        30.5,
        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 72)),
    );

    let info_x = c.left() + 104.0 + off.x;
    let name = ellipsize_end(p, &profile.display_name(), bold(28.0), 360.0);
    paint_text(
        p,
        Pos2::new(info_x, c.top() + 81.0 + off.y),
        Align2::LEFT_TOP,
        &name,
        bold(28.0),
        WHITE,
        -0.6,
        f32::INFINITY,
        None,
    );
    let handle_text = profile.handle();
    let handle = ellipsize_end(p, &handle_text, medium(14.5), 370.0);
    paint_text(
        p,
        Pos2::new(info_x, c.top() + 116.0 + off.y),
        Align2::LEFT_TOP,
        &handle,
        medium(14.5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 160),
        0.0,
        f32::INFINITY,
        None,
    );

    // ---- Actions: Edit profile (primary) + Logout (grey, on the right) -----
    let btn_y = c.top() + 82.0 + off.y;
    let btn_h = 44.0;
    let logout_rect = Rect::from_min_size(
        Pos2::new(c.right() - 28.0 - 112.0 + off.x, btn_y),
        vec2(112.0, btn_h),
    );
    let edit_rect = Rect::from_min_size(
        Pos2::new(logout_rect.left() - 10.0 - 236.0, btn_y),
        vec2(236.0, btn_h),
    );
    let edit = Button::new("account_edit_profile", "Редактировать профиль")
        .icon(Icon::External)
        .variant(ButtonVariant::Primary)
        .font_size(13.8)
        .radius(22.0)
        .show(ui, edit_rect, app.time);
    if edit.clicked() {
        app.open_profile_editor();
    }
    if logout_button(ui, logout_rect, app.time) {
        app.logout_confirm_open = true;
    }

    // ---- Bottom row: EMAIL + "В THEBUTCHERID С" -----------------------------
    let cap_font = medium(10.5);
    let val_font = semibold(14.5);
    let cap_color = Color32::from_rgba_unmultiplied(255, 255, 255, 118);
    let val_color = Color32::from_rgba_unmultiplied(255, 255, 255, 236);
    let bx = c.left() + 28.0 + off.x;
    paint_text(
        p,
        Pos2::new(bx, c.bottom() - 46.0 + off.y),
        Align2::LEFT_CENTER,
        "EMAIL",
        cap_font.clone(),
        cap_color,
        0.13,
        f32::INFINITY,
        None,
    );
    let email_text = if !profile.email.trim().is_empty() {
        profile.email.trim().to_owned()
    } else {
        "не указан".to_owned()
    };
    let email_color = if profile.email.trim().is_empty() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 120)
    } else {
        val_color
    };
    let email = ellipsize_end(p, &email_text, val_font.clone(), 400.0);
    paint_text(
        p,
        Pos2::new(bx, c.bottom() - 23.0 + off.y),
        Align2::LEFT_CENTER,
        &email,
        val_font.clone(),
        email_color,
        0.0,
        f32::INFINITY,
        None,
    );

    let rx = c.right() - 28.0 + off.x;
    paint_text(
        p,
        Pos2::new(rx, c.bottom() - 46.0 + off.y),
        Align2::RIGHT_CENTER,
        "В THEBUTCHERID С",
        cap_font,
        cap_color,
        0.13,
        f32::INFINITY,
        None,
    );
    let date = format_profile_date(profile);
    paint_text(
        p,
        Pos2::new(rx, c.bottom() - 23.0 + off.y),
        Align2::RIGHT_CENTER,
        &date,
        val_font,
        val_color,
        0.0,
        f32::INFINITY,
        None,
    );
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

// ---------------------------------------------------------------------------
// TheButcherID profile card extras: hover overlay, buttons, logout warning
// ---------------------------------------------------------------------------

fn rounded_rect_outline(rect: Rect, radius: f32, arc_steps: usize, edge_steps: usize) -> Vec<Pos2> {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let corners = [
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0_f32),
        (Pos2::new(rect.right() - r, rect.top() + r), 270.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
    ];
    let mut pts: Vec<Pos2> = Vec::new();
    for (idx, (center, start)) in corners.iter().enumerate() {
        let first = if idx == 0 { 0 } else { 1 };
        for i in first..=arc_steps {
            let a = (start + 90.0 * i as f32 / arc_steps as f32).to_radians();
            pts.push(*center + vec2(a.cos(), a.sin()) * r);
        }
        let end_pt = *pts.last().unwrap();
        let (next_center, next_start) = corners[(idx + 1) % 4];
        let a_next = next_start.to_radians();
        let start_pt = next_center + vec2(a_next.cos(), a_next.sin()) * r;
        for k in 1..edge_steps {
            let t = k as f32 / edge_steps as f32;
            pts.push(end_pt + (start_pt - end_pt) * t);
        }
    }
    pts
}

/// Cursor-following glare + animated diagonal sheen drawn only inside the
/// card's rounded silhouette.
fn paint_profile_card_overlay(
    p: &egui::Painter,
    card: Rect,
    radius: f32,
    pointer: Pos2,
    hover: f32,
    time: f32,
) {
    use eframe::egui::epaint::{Mesh, Vertex};
    let hover = hover.clamp(0.0, 1.0);
    if hover <= 0.002 {
        return;
    }
    let boundary = rounded_rect_outline(card, radius, 10, 10);
    let center = card.center();
    let rings = 9usize;
    let alpha_at = |pos: Pos2| -> u8 {
        let d = pos.distance(pointer);
        let glare = (1.0 - (d / 370.0)).clamp(0.0, 1.0);
        let glare_a = 0.12 * glare * glare;
        let nx = (pos.x - card.left()) / card.width();
        let ny = (pos.y - card.top()) / card.height();
        let proj = nx * 0.86 + ny * 0.5;
        let sweep = ((time / 3.6).rem_euclid(1.0)) * 1.8 - 0.25;
        let band = (-((proj - sweep) / 0.10).powi(2)).exp();
        let sheen_a = 0.055 * band;
        (((glare_a + sheen_a) * hover).clamp(0.0, 0.35) * 255.0).round() as u8
    };
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: Color32::from_rgba_unmultiplied(255, 255, 255, alpha_at(center)),
    });
    let n = boundary.len();
    for ring in 1..=rings {
        let s = ring as f32 / rings as f32;
        for b in &boundary {
            let pos = center + (*b - center) * s;
            mesh.vertices.push(Vertex {
                pos,
                uv: Pos2::ZERO,
                color: Color32::from_rgba_unmultiplied(255, 255, 255, alpha_at(pos)),
            });
        }
    }
    for i in 0..n {
        let a = 1 + i as u32;
        let b = 1 + ((i + 1) % n) as u32;
        mesh.indices.extend_from_slice(&[0, a, b]);
    }
    for ring in 1..rings {
        let base0 = 1 + ((ring - 1) * n) as u32;
        let base1 = 1 + (ring * n) as u32;
        for i in 0..n {
            let j = (i + 1) % n;
            let a = base0 + i as u32;
            let b = base0 + j as u32;
            let c = base1 + i as u32;
            let d = base1 + j as u32;
            mesh.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Grey "Выйти" button on the right: red highlight on hover, no click sound.
fn logout_button(ui: &mut Ui, rect: Rect, time: f32) -> bool {
    let _ = time;
    let ctx = ui.ctx().clone();
    let id = ui.id().with("account_logout_btn");
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered()
        || std::env::var_os("THE_BUTCHER_LOGOUT_HOVER_PREVIEW").is_some();
    let hover_t = ctx.animate_bool_with_time(id.with("hov"), hovered, 0.16);
    let press_t = ctx.animate_bool_with_time(id.with("down"), resp.is_pointer_button_down_on(), 0.07);
    let p = ui.painter().clone();
    let r = rect.shrink(press_t * 1.2);
    let fill = mix(
        Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        Color32::from_rgba_unmultiplied(229, 72, 77, 46),
        hover_t,
    );
    p.rect_filled(r, cr(22.0), fill);
    let stroke = mix(
        Color32::from_rgba_unmultiplied(255, 255, 255, 34),
        Color32::from_rgba_unmultiplied(255, 120, 128, 120),
        hover_t,
    );
    p.rect_stroke(r, cr(22.0), Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    let text_color = mix(
        Color32::from_rgb(206, 214, 224),
        Color32::from_rgb(255, 132, 140),
        hover_t,
    );
    let galley = layout(&p, "Выйти", semibold(13.6), text_color, 0.05, f32::INFINITY, None);
    let icon_size = 16.0;
    let content_w = icon_size + 7.0 + galley.size().x;
    let cx = r.center().x - content_w * 0.5;
    icons::draw_icon(
        &p,
        Icon::LogOut,
        Pos2::new(cx + icon_size * 0.5, r.center().y),
        icon_size,
        text_color,
    );
    p.galley(
        Pos2::new(cx + icon_size + 7.0, r.center().y - galley.size().y * 0.5 - 0.5),
        galley,
        text_color,
    );
    let clicked = resp.clicked();
    resp.on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

/// Destructive red button for the logout confirmation dialog.
fn danger_button(ui: &mut Ui, rect: Rect, label: &str, icon: Icon) -> bool {
    let ctx = ui.ctx().clone();
    let id = ui.id().with(("danger_btn", label));
    let resp = ui.interact(rect, id, Sense::click());
    let hover_t = ctx.animate_bool_with_time(id.with("hov"), resp.hovered(), 0.14);
    let press_t = ctx.animate_bool_with_time(id.with("down"), resp.is_pointer_button_down_on(), 0.07);
    let p = ui.painter().clone();
    let r = rect.shrink(press_t * 1.2);
    let fill = mix(
        Color32::from_rgb(200, 54, 63),
        Color32::from_rgb(226, 76, 84),
        hover_t,
    );
    p.rect_filled(r, cr(21.0), fill);
    let galley = layout(&p, label, semibold(13.8), WHITE, 0.05, f32::INFINITY, None);
    let icon_size = 16.0;
    let content_w = icon_size + 7.0 + galley.size().x;
    let cx = r.center().x - content_w * 0.5;
    icons::draw_icon(
        &p,
        icon,
        Pos2::new(cx + icon_size * 0.5, r.center().y),
        icon_size,
        WHITE,
    );
    p.galley(
        Pos2::new(cx + icon_size + 7.0, r.center().y - galley.size().y * 0.5 - 0.5),
        galley,
        WHITE,
    );
    let clicked = resp.clicked();
    resp.on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

/// Modal warning shown before signing out. Rendered above the page (below the
/// garland); Esc or a click outside cancels.
pub fn logout_confirm(app: &mut LauncherApp, ui: &mut Ui, full: Rect) {
    if !app.logout_confirm_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let blocker = ui.interact(full, ui.id().with("logout_confirm_block"), Sense::click());
    p.rect_filled(full, cr(22.0), Color32::from_rgba_unmultiplied(6, 8, 12, 150));

    let panel = Rect::from_center_size(full.center() + vec2(0.0, -8.0), vec2(478.0, 246.0));
    fx::card(&p, panel, 20.0, Color32::from_rgb(18, 25, 36));

    let icon_c = Pos2::new(panel.left() + 44.0, panel.top() + 46.0);
    p.circle_filled(icon_c, 19.0, Color32::from_rgba_unmultiplied(229, 72, 77, 40));
    icons::draw_icon(&p, Icon::Alert, icon_c, 19.0, Color32::from_rgb(255, 128, 136));
    paint_text(
        &p,
        Pos2::new(panel.left() + 76.0, panel.top() + 32.0),
        Align2::LEFT_TOP,
        "Выйти из аккаунта?",
        bold(22.0),
        INK,
        -0.3,
        f32::INFINITY,
        None,
    );
    paint_text(
        &p,
        Pos2::new(panel.left() + 28.0, panel.top() + 88.0),
        Align2::LEFT_TOP,
        "Прогресс и настройки останутся в TheButcherID. На этом компьютере профиль будет удалён, а синхронизация остановится — чтобы продолжить, нужно будет войти снова.",
        text(12.8),
        Color32::from_rgb(160, 175, 193),
        0.04,
        panel.width() - 56.0,
        Some(19.5),
    );

    let btn_y = panel.bottom() - 28.0 - 42.0;
    let confirm_rect = Rect::from_min_size(
        Pos2::new(panel.right() - 28.0 - 160.0, btn_y),
        vec2(160.0, 42.0),
    );
    let cancel_rect = Rect::from_min_size(
        Pos2::new(confirm_rect.left() - 10.0 - 140.0, btn_y),
        vec2(140.0, 42.0),
    );
    let cancel = Button::new("logout_confirm_cancel", "Отмена")
        .variant(ButtonVariant::Secondary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, cancel_rect, app.time);
    let confirm = danger_button(ui, confirm_rect, "Выйти", Icon::LogOut);

    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let outside_click = blocker.clicked()
        && pointer.map(|pos| !panel.contains(pos)).unwrap_or(false);
    if cancel.clicked() || outside_click {
        app.logout_confirm_open = false;
    } else if confirm {
        app.logout_confirm_open = false;
        app.sign_out_account();
    }
}

