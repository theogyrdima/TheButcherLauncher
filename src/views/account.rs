//! Account — sign-in through TheButcherID (Google / Telegram on the website),
//! profile and cloud progress + settings sync.
//!
//! Follows the black-and-white non-Home theme: near-black cards over the acrylic
//! backdrop, opaque white buttons with dark labels, no accent colour.

use crate::account::{AccountProfile, Provider, SignInPhase};
use crate::app::*;
use crate::fx;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use crate::widgets::{Button, ButtonVariant};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, StrokeKind, Ui, vec2};

const MAIN_CARD_H: f32 = 236.0;
const AUX_CARD_H: f32 = 190.0;
const CARD_GAP: f32 = 12.0;

fn card_fill() -> Color32 {
    CARD
}

fn icon_disc_fill() -> Color32 {
    Color32::from_rgb(28, 28, 33)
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
        if profile_card_unavailable(app) {
            profile_unavailable_card(&p, main);
        } else if !profile_card_ready(app) {
            profile_loading_card(&p, main, app.time);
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

/// True when the embedded TheButcherID HTML card cannot be shown (WebView2
/// missing/disabled, or the offscreen screenshot harness where child windows
/// are not part of the captured OpenGL frame).
fn profile_card_unavailable(app: &LauncherApp) -> bool {
    #[cfg(windows)]
    {
        app.profile_webview_failed
            || app.screenshot.is_some()
            || crate::profile_webview::disabled_by_env()
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        true
    }
}

fn profile_unavailable_card(p: &egui::Painter, c: Rect) {
    fx::card(p, c, 22.0, card_fill());
    card_label(p, c, Icon::Account, "Профиль TheButcherID");
    paint_text(
        p,
        Pos2::new(c.center().x, c.top() + 118.0),
        Align2::CENTER_CENTER,
        "Профиль недоступен",
        bold(22.0),
        INK,
        -0.3,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(c.center().x, c.top() + 152.0),
        Align2::CENTER_CENTER,
        "Не удалось загрузить карточку профиля. Перезапустите лаунчер или попробуйте позже.",
        text(13.5),
        MUTED,
        0.02,
        c.width() - 96.0,
        Some(20.0),
    );
}

/// True once the embedded card can cover its rect: either the preloaded
/// WebView2 is already visible, or it exists and is about to be shown. This
/// prevents drawing the full-size loading placeholder (and its border) behind
/// the real compact profile card, which used to peek out underneath it.
fn profile_card_ready(app: &LauncherApp) -> bool {
    #[cfg(windows)]
    {
        app.profile_webview_shown || app.profile_webview.is_some()
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}

/// Empty TheButcherID card silhouette shown while the embedded HTML card is
/// still loading (first startup / sign-in). Disappears as soon as the real
/// card is composited on top.
fn profile_loading_card(p: &egui::Painter, c: Rect, time: f32) {
    fx::card(p, c, 28.0, Color32::from_rgb(21, 21, 24));
    p.rect_stroke(
        c,
        28.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        StrokeKind::Inside,
    );

    let center = Pos2::new(c.center().x, c.center().y - 12.0);
    let radius = 13.0;
    p.circle_stroke(
        center,
        radius,
        Stroke::new(2.6_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 32)),
    );
    let start = (time * 3.4).rem_euclid(std::f32::consts::TAU);
    let mut arc = Vec::with_capacity(25);
    for i in 0..=24 {
        let a = start + i as f32 / 24.0 * 1.9;
        arc.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    p.add(egui::Shape::line(
        arc,
        Stroke::new(2.6_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 228)),
    ));
    paint_text(
        p,
        Pos2::new(c.center().x, c.center().y + 20.0),
        Align2::CENTER_CENTER,
        "Загружаем профиль…",
        medium(13.2),
        Color32::from_rgba_unmultiplied(255, 255, 255, 165),
        0.01,
        f32::INFINITY,
        None,
    );
}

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

    let status_y = c.top() + 82.0;
    let icon_x = c.left() + 30.0;
    let text_x = c.left() + 46.0;
    let max_w = c.width() - if _app.wallet.is_some() { 230.0 } else { 66.0 };
    if let Some(wallet) = &_app.wallet {
        paint_text(
            p,
            Pos2::new(c.right() - 22.0, status_y - 0.5),
            Align2::RIGHT_CENTER,
            &format!("MiBucks: {}", crate::wallet::format_coins(wallet.coins)),
            medium(12.6),
            INK,
            0.04,
            f32::INFINITY,
            None,
        );
    }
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
                ProgressOp::AutoLink => "Синхронизация…",
                ProgressOp::Upload => "Сохраняем прогресс…",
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
                    format!("Прогресс сохранён · {}", format_sync_time(*at))
                }
                SyncDisplay::Downloaded => {
                    format!("Прогресс загружен · {}", format_sync_time(*at))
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
        ProgressState::Error(_) => {
            icons::draw_icon(p, Icon::Alert, Pos2::new(icon_x, status_y), 14.0, ERROR);
            paint_text(
                p,
                Pos2::new(text_x, status_y - 0.5),
                Align2::LEFT_CENTER,
                "Не удалось синхронизировать прогресс",
                medium(12.4),
                ERROR,
                0.04,
                max_w,
                None,
            );
        }
    }

    paint_text(
        p,
        Pos2::new(c.left() + 24.0, c.top() + 112.0),
        Align2::LEFT_TOP,
        "Прогресс игры и ваши настройки сохраняются в аккаунте. Синхронизация происходит автоматически.",
        text(12.2),
        Color32::from_rgb(160, 161, 167),
        0.04,
        c.width() - 48.0,
        Some(18.0),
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
        Pos2::new(left, c.top() + 38.0),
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
        Pos2::new(left, c.top() + 78.0),
        Align2::LEFT_TOP,
        "Откроется браузер TheButcherID. Войдите через Google или Telegram и разрешите доступ — профиль, настройки и прогресс появятся в лаунчере.",
        text(13.2),
        Color32::from_rgb(166, 167, 173),
        0.05,
        500.0,
        Some(19.5),
    );

    let btn_y = c.top() + 144.0;
    let btn_h = 44.0;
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
    let status_y = c.top() + 206.0;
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
    let center = Pos2::new(c.right() - 124.0, c.top() + 118.0);
    p.circle_filled(center, 64.0, icon_disc_fill());
    icons::draw_icon(p, Icon::Account, center + vec2(0.0, -1.0), 52.0, INK_SOFT);

    let badge_y = center.y + 54.0;
    let google_badge = Pos2::new(center.x - 34.0, badge_y);
    p.circle_filled(google_badge, 20.0, card_fill());
    p.circle_filled(google_badge, 18.0, WHITE);
    icons::draw_icon(p, Icon::Google, google_badge, 19.0, Color32::from_rgb(15, 15, 17));
    let tg_badge = Pos2::new(center.x + 34.0, badge_y);
    p.circle_filled(tg_badge, 20.0, card_fill());
    p.circle_filled(tg_badge, 18.0, WHITE);
    icons::draw_icon(p, Icon::Telegram, tg_badge, 19.0, Color32::from_rgb(15, 15, 17));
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
        Pos2::new(left, c.top() + 38.0),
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
            "Завершаем вход и загружаем профиль. Это займёт пару секунд.".to_owned()
        }
    };
    paint_text(
        p,
        Pos2::new(left, c.top() + 76.0),
        Align2::LEFT_TOP,
        &desc,
        text(13.2),
        Color32::from_rgb(166, 167, 173),
        0.05,
        520.0,
        Some(19.5),
    );

    let btn_y = c.top() + 144.0;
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

    let status_y = c.top() + 206.0;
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
                SignInPhase::Exchanging => "Завершаем вход…",
            },
            text(12.0),
            MUTED,
            0.05,
            f32::INFINITY,
            None,
        );
    }

    // Right-hand visual: provider glyph inside a rotating spinner arc.
    let center = Pos2::new(c.right() - 124.0, c.top() + 118.0);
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
            "Синхронизация",
            "Настройки и прогресс игр сохраняются в вашем аккаунте.",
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

fn provider_icon(provider: Provider) -> Icon {
    match provider {
        Provider::Google => Icon::Google,
        Provider::Telegram => Icon::Telegram,
        Provider::TheButcherId => Icon::Snowflake,
    }
}
