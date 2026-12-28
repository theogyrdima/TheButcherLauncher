//! Account — Google / Telegram sign-in, profile and OAuth client setup.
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
    card_label(&p, main, Icon::Account, "Профиль TheButcher");

    let signed_in = app.account.is_some() && app.sign_in.is_none();
    if app.sign_in.is_some() {
        waiting_card(app, ui, &p, main);
    } else if let Some(profile) = app.account.clone() {
        if app.account_editing {
            edit_name_card(app, ui, &p, main, &profile);
        } else {
            signed_in_card(app, ui, &p, main, &profile);
        }
    } else {
        signed_out_card(app, ui, &p, main);
    }

    if signed_in && app.account_aux_tab == AccountAuxTab::Progress {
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

fn progress_card(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, c: Rect) {
    let ctx = ui.ctx().clone();
    card_label(p, c, Icon::Refresh, "Прогресс в аккаунте");

    let switch_rect = Rect::from_min_size(
        Pos2::new(c.right() - 20.0 - 176.0, c.top() + 9.0),
        vec2(176.0, 30.0),
    );
    let switch = pill_link(ui, switch_rect, "account_tab_telegram", "Настройка Telegram", app.time);
    if switch.clicked() {
        app.account_aux_tab = AccountAuxTab::Telegram;
    }

    let busy = app.progress_rx.is_some();
    let status_y = c.top() + 78.0;
    let icon_x = c.left() + 30.0;
    let text_x = c.left() + 46.0;
    let max_w = c.width() - 66.0;
    match &app.progress_state {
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
            icons::spinner(p, Pos2::new(icon_x, status_y), 5.0, 1.8, app.time * 320.0, WHITE);
            let label = match op {
                ProgressOp::AutoLink => "Синхронизация с Firebase…",
                ProgressOp::Upload => "Сохраняем прогресс в аккаунт…",
                ProgressOp::Download => "Загружаем прогресс из аккаунта…",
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
        ProgressState::Synced { at, uploaded } => {
            let text = if *uploaded {
                format!("Прогресс сохранён в аккаунт · {}", format_sync_time(*at))
            } else {
                format!("Прогресс загружен из аккаунта · {}", format_sync_time(*at))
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
        Pos2::new(c.left() + 24.0, c.top() + 106.0),
        Align2::LEFT_TOP,
        "Прогресс MiStrike (реестр Windows) сохраняется в Firebase при выходе из игры и загружается при входе в аккаунт. Кнопки ниже — для ручной синхронизации.",
        text(11.8),
        Color32::from_rgb(153, 168, 186),
        0.04,
        c.width() - 48.0,
        Some(17.5),
    );

    let btn_y = c.top() + 162.0;
    let btn_h = 42.0;
    let save_rect = Rect::from_min_size(Pos2::new(c.left() + 22.0, btn_y), vec2(232.0, btn_h));
    let save = Button::new("progress_upload", "Сохранить в аккаунт")
        .icon(Icon::Refresh)
        .variant(ButtonVariant::Secondary)
        .font_size(13.4)
        .radius(21.0)
        .show(ui, save_rect, app.time);
    if save.clicked() && !busy {
        app.start_progress_sync(ProgressOp::Upload, &ctx);
    }

    let load_rect = Rect::from_min_size(Pos2::new(save_rect.right() + 10.0, btn_y), vec2(246.0, btn_h));
    let load = Button::new("progress_download", "Загрузить из аккаунта")
        .icon(Icon::Reset)
        .variant(ButtonVariant::Secondary)
        .font_size(13.4)
        .radius(21.0)
        .show(ui, load_rect, app.time);
    if load.clicked() && !busy {
        app.start_progress_sync(ProgressOp::Download, &ctx);
    }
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
        "Войдите в аккаунт",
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
        "Войдите через Google или Telegram — профиль сохранится на этом компьютере и появится в лаунчере.",
        text(13.2),
        Color32::from_rgb(160, 175, 193),
        0.05,
        490.0,
        Some(19.5),
    );

    let btn_y = c.top() + 174.0;
    let btn_h = 46.0;
    let btn_w = 228.0;
    let google_rect = Rect::from_min_size(Pos2::new(left, btn_y), vec2(btn_w, btn_h));
    let tg_rect = Rect::from_min_size(Pos2::new(left + btn_w + 12.0, btn_y), vec2(btn_w, btn_h));

    let google = Button::new("account_google", "Войти через Google")
        .icon(Icon::Google)
        .variant(ButtonVariant::Primary)
        .font_size(14.2)
        .radius(23.0)
        .show(ui, google_rect, app.time);
    if google.clicked() {
        app.start_account_sign_in(Provider::Google, &ctx);
    }

    let telegram = Button::new("account_telegram", "Войти через Telegram")
        .icon(Icon::Telegram)
        .variant(ButtonVariant::Secondary)
        .font_size(14.2)
        .radius(23.0)
        .show(ui, tg_rect, app.time);
    if telegram.clicked() {
        app.start_account_sign_in(Provider::Telegram, &ctx);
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
            "Откроется браузер: подтвердите вход и вернитесь в лаунчер.",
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
        SignInPhase::Waiting => format!(
            "Открыли браузер? Подтвердите вход через {} и вернитесь в лаунчер — вход завершится автоматически.",
            provider.title()
        ),
        SignInPhase::Exchanging => {
            "Проверяем ответ сервиса и загружаем профиль. Это займёт пару секунд.".to_owned()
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
    let provider_icon = match provider {
        Provider::Google => Icon::Google,
        Provider::Telegram => Icon::Telegram,
    };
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

    // Initials avatar.
    let avatar = Pos2::new(left + 52.0, c.top() + 166.0);
    p.circle_filled(avatar, 48.0, WHITE);
    let initials = profile.initials();
    paint_text(
        p,
        avatar + vec2(0.0, -1.0),
        Align2::CENTER_CENTER,
        &initials,
        bold(30.0),
        Color32::from_rgb(13, 22, 33),
        0.5,
        f32::INFINITY,
        None,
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

    let provider_icon = match profile.provider {
        Provider::Google => Icon::Google,
        Provider::Telegram => Icon::Telegram,
    };
    let meta_y = c.top() + 170.0;
    icons::draw_icon(p, provider_icon, Pos2::new(info_x + 7.0, meta_y), 15.0, MUTED);
    paint_text(
        p,
        Pos2::new(info_x + 22.0, meta_y - 0.5),
        Align2::LEFT_CENTER,
        &format!(
            "Вход через {} · {}",
            profile.provider.title(),
            profile.signed_in_date()
        ),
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

    let edit_rect = Rect::from_min_size(Pos2::new(out_rect.right() + 10.0, c.top() + 222.0), vec2(188.0, 42.0));
    let edit = Button::new("account_edit_name", "Редактировать")
        .icon(Icon::Settings)
        .variant(ButtonVariant::Secondary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, edit_rect, app.time);
    if edit.clicked() {
        app.begin_account_name_edit();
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
// Card 1: editing the local profile name
// ---------------------------------------------------------------------------

fn edit_name_card(
    app: &mut LauncherApp,
    ui: &mut Ui,
    p: &egui::Painter,
    c: Rect,
    profile: &AccountProfile,
) {
    let left = c.left() + 30.0;

    paint_text(
        p,
        Pos2::new(left, c.top() + 62.0),
        Align2::LEFT_TOP,
        "Имя профиля",
        bold(25.0),
        INK,
        -0.3,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(left, c.top() + 102.0),
        Align2::LEFT_TOP,
        "Новое имя отображается только в лаунчере и не меняет данные Google или Telegram.",
        text(12.8),
        Color32::from_rgb(160, 175, 193),
        0.04,
        500.0,
        Some(18.5),
    );

    let now_time = app.time;
    let invalid = app.account_name_input.trim().is_empty();
    let input_rect = Rect::from_min_size(Pos2::new(left, c.top() + 154.0), vec2(440.0, 40.0));
    let resp = widgets::text_input(
        ui,
        input_rect,
        "account_name_input",
        &mut app.account_name_input,
        "Ваше имя",
        now_time,
        invalid,
        false,
    );
    let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if resp.changed() && app.account_error.is_some() {
        app.account_error = None;
    }

    let hint_y = c.top() + 212.0;
    if let Some(err) = &app.account_error {
        let msg = ellipsize_end(p, err, medium(11.8), 520.0);
        icons::draw_icon(p, Icon::Alert, Pos2::new(left + 7.0, hint_y), 13.0, ERROR);
        paint_text(
            p,
            Pos2::new(left + 20.0, hint_y - 0.5),
            Align2::LEFT_CENTER,
            &msg,
            medium(11.8),
            ERROR,
            0.04,
            f32::INFINITY,
            None,
        );
    } else {
        paint_text(
            p,
            Pos2::new(left, hint_y),
            Align2::LEFT_CENTER,
            "Имя можно изменить в любой момент.",
            text(11.6),
            DIM,
            0.04,
            f32::INFINITY,
            None,
        );
    }

    let save_rect = Rect::from_min_size(Pos2::new(left, c.top() + 230.0), vec2(170.0, 42.0));
    let save = Button::new("account_name_save", "Сохранить")
        .icon(Icon::Check)
        .variant(ButtonVariant::Primary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, save_rect, app.time);
    let cancel_rect = Rect::from_min_size(Pos2::new(save_rect.right() + 10.0, c.top() + 230.0), vec2(140.0, 42.0));
    let cancel = Button::new("account_name_cancel", "Отмена")
        .variant(ButtonVariant::Secondary)
        .font_size(13.8)
        .radius(21.0)
        .show(ui, cancel_rect, app.time);

    if save.clicked() || enter {
        app.save_account_name();
    } else if cancel.clicked() {
        app.cancel_account_name_edit();
    }

    // Right-hand visual keeps the provider identity visible while editing.
    let provider_icon = match profile.provider {
        Provider::Google => Icon::Google,
        Provider::Telegram => Icon::Telegram,
    };
    let center = Pos2::new(c.right() - 124.0, c.top() + 158.0);
    p.circle_filled(center, 64.0, icon_disc_fill());
    icons::draw_icon(p, provider_icon, center, 50.0, INK_SOFT);
    paint_text(
        p,
        Pos2::new(center.x, center.y + 86.0),
        Align2::CENTER_CENTER,
        &format!("Вход через {}", profile.provider.title()),
        text(11.4),
        MUTED,
        0.05,
        f32::INFINITY,
        None,
    );
}

// ---------------------------------------------------------------------------
// Card 2: Telegram login setup (Google OAuth is built into the launcher)
// ---------------------------------------------------------------------------

fn setup_card(app: &mut LauncherApp, ui: &mut Ui, p: &egui::Painter, c: Rect) {
    card_label(p, c, Icon::Settings, "Настройка Telegram");
    let signed_in = app.account.is_some() && app.sign_in.is_none();
    if signed_in {
        let back_rect = Rect::from_min_size(
            Pos2::new(c.right() - 20.0 - 122.0, c.top() + 9.0),
            vec2(122.0, 30.0),
        );
        if pill_link(ui, back_rect, "account_back_progress", "К прогрессу", app.time).clicked() {
            app.account_aux_tab = AccountAuxTab::Progress;
        }
    }

    let ready = app.account_config.all_ready();
    let expanded = app.account_setup_open || !ready;

    if !expanded {
        // Collapsed summary: Google works out of the box, Telegram is configured.
        let icon_y = c.top() + 76.0;
        icons::draw_icon(p, Icon::Check, Pos2::new(c.left() + 30.0, icon_y), 14.0, WHITE);
        paint_text(
            p,
            Pos2::new(c.left() + 44.0, icon_y - 0.5),
            Align2::LEFT_CENTER,
            "Google — встроен",
            medium(13.2),
            INK,
            0.05,
            f32::INFINITY,
            None,
        );
        icons::draw_icon(p, Icon::Check, Pos2::new(c.left() + 240.0, icon_y), 14.0, WHITE);
        paint_text(
            p,
            Pos2::new(c.left() + 254.0, icon_y - 0.5),
            Align2::LEFT_CENTER,
            "Telegram — настроен",
            medium(13.2),
            INK,
            0.05,
            f32::INFINITY,
            None,
        );

        let redirect_line = ellipsize_end(
            p,
            &format!(
                "Telegram Redirect URI: {}",
                app.account_config.effective_telegram_redirect()
            ),
            text(11.6),
            c.width() - 48.0,
        );
        paint_text(
            p,
            Pos2::new(c.left() + 24.0, c.top() + 112.0),
            Align2::LEFT_CENTER,
            &redirect_line,
            text(11.6),
            MUTED,
            0.04,
            f32::INFINITY,
            None,
        );
        paint_text(
            p,
            Pos2::new(c.left() + 24.0, c.top() + 136.0),
            Align2::LEFT_CENTER,
            "Google OAuth уже встроен в лаунчер · ключи Telegram хранятся локально в oauth.json",
            text(11.2),
            DIM,
            0.04,
            f32::INFINITY,
            None,
        );

        let edit_rect = Rect::from_min_size(Pos2::new(c.left() + 22.0, c.top() + 168.0), vec2(160.0, 36.0));
        let edit_btn = Button::new("account_setup_open", "Настроить")
            .icon(Icon::Settings)
            .variant(ButtonVariant::Secondary)
            .font_size(13.2)
            .radius(18.0)
            .show(ui, edit_rect, app.time);
        if edit_btn.clicked() {
            app.account_setup_open = true;
            app.account_setup = app.account_config.clone();
            if app.account_setup.telegram_redirect_uri.trim().is_empty() {
                app.account_setup.telegram_redirect_uri =
                    account::TELEGRAM_CALLBACK_PAGE.to_owned();
            }
            app.account_setup_dirty = false;
            app.account_setup_saved = false;
        }
        return;
    }

    // Expanded editor: Telegram Client ID + Client Secret only.
    if ready {
        let gutter = if signed_in { 122.0 + 8.0 } else { 0.0 };
        let collapse_rect = Rect::from_min_size(
            Pos2::new(c.right() - 20.0 - 112.0 - gutter, c.top() + 9.0),
            vec2(112.0, 30.0),
        );
        let collapse = pill_link(ui, collapse_rect, "account_setup_collapse", "Свернуть", app.time);
        if collapse.clicked() {
            app.account_setup_open = false;
        }
    }

    let inner_left = c.left() + 22.0;
    let gap = 14.0;
    let col_w = (c.width() - 44.0 - gap) * 0.5;
    let input_h = 34.0;
    let label_y = c.top() + 52.0;
    let input_y = c.top() + 62.0;

    let now_time = app.time;
    let mut changed = false;

    paint_text(
        p,
        Pos2::new(inner_left, label_y),
        Align2::LEFT_CENTER,
        "Telegram Client ID",
        medium(10.8),
        MUTED,
        0.2,
        f32::INFINITY,
        None,
    );
    let tg_left = inner_left + col_w + gap;
    paint_text(
        p,
        Pos2::new(tg_left, label_y),
        Align2::LEFT_CENTER,
        "Telegram Client Secret",
        medium(10.8),
        MUTED,
        0.2,
        f32::INFINITY,
        None,
    );

    {
        let r = Rect::from_min_size(Pos2::new(inner_left, input_y), vec2(col_w, input_h));
        let resp = widgets::text_input(
            ui,
            r,
            "account_telegram_client_id",
            &mut app.account_setup.telegram_client_id,
            "1234567890",
            now_time,
            false,
            false,
        );
        changed |= resp.changed();
    }
    {
        let r = Rect::from_min_size(Pos2::new(tg_left, input_y), vec2(col_w, input_h));
        let resp = widgets::text_input(
            ui,
            r,
            "account_telegram_client_secret",
            &mut app.account_setup.telegram_client_secret,
            "Client Secret из BotFather",
            now_time,
            false,
            true,
        );
        changed |= resp.changed();
    }

    if changed {
        app.account_setup_dirty = true;
        app.account_setup_saved = false;
    }

    // Helper lines: BotFather setup and the exact Redirect URI to register.
    paint_text(
        p,
        Pos2::new(inner_left, c.top() + 122.0),
        Align2::LEFT_CENTER,
        "BotFather → Login Widget → OpenID Connect (RS256). Google уже встроен в лаунчер и настроек не требует.",
        text(10.6),
        DIM,
        0.03,
        c.width() - 44.0,
        None,
    );
    let redirect_text = format!(
        "Telegram Redirect URI для BotFather: {}",
        app.account_config.effective_telegram_redirect()
    );
    paint_text(
        p,
        Pos2::new(inner_left, c.top() + 138.0),
        Align2::LEFT_CENTER,
        &ellipsize_end(p, &redirect_text, text(10.6), c.width() - 44.0),
        text(10.6),
        MUTED,
        0.03,
        f32::INFINITY,
        None,
    );

    // Save button + status.
    let save_rect = Rect::from_min_size(Pos2::new(inner_left, c.top() + 166.0), vec2(168.0, 34.0));
    let save = Button::new("account_setup_save", "Сохранить")
        .icon(Icon::Check)
        .variant(ButtonVariant::Primary)
        .font_size(13.2)
        .radius(17.0)
        .show(ui, save_rect, app.time);
    if save.clicked() {
        app.save_account_setup();
    }

    let status_y = save_rect.center().y;
    if app.account_setup_saved && !app.account_setup_dirty {
        icons::draw_icon(p, Icon::Check, Pos2::new(save_rect.right() + 22.0, status_y), 13.0, GREEN);
        paint_text(
            p,
            Pos2::new(save_rect.right() + 36.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            "Сохранено",
            medium(12.0),
            mix(GREEN, WHITE, 0.4),
            0.05,
            f32::INFINITY,
            None,
        );
    } else {
        paint_text(
            p,
            Pos2::new(save_rect.right() + 16.0, status_y - 0.5),
            Align2::LEFT_CENTER,
            "Ключи хранятся локально в oauth.json и не попадают в репозиторий.",
            text(11.2),
            DIM,
            0.04,
            f32::INFINITY,
            None,
        );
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

/// Small opaque white pill used for secondary actions ("Настроить", "Свернуть").
fn pill_link(ui: &mut Ui, rect: Rect, id_salt: &str, label: &str, time: f32) -> egui::Response {
    Button::new(id_salt, label)
        .variant(ButtonVariant::Secondary)
        .font_size(12.2)
        .radius(rect.height() * 0.5)
        .show(ui, rect, time)
}
