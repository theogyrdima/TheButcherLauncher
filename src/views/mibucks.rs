//! MiBucks - the real TheButcherID wallet section embedded through WebView2.
//!
//! The custom balance/history UI was replaced by TheButcherID's own MiBucks
//! page (`/app/wallet?embed=launcher`): balance, admin controls, analytics and
//! operation history now come straight from TheButcherID. This module only
//! draws the launcher header and a loading/error notice behind the transparent
//! webview while it loads.

use crate::app::*;
use crate::fx;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Ui, vec2};

/// Area occupied by the embedded TheButcherID page (below the launcher header).
pub fn embed_rect_for(page: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(page.left(), page.top() + 82.0),
        Pos2::new(page.right(), page.bottom()),
    )
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();
    chrome::page_header(app, ui, rect, "MiBucks");

    // Small refresh button next to the title; the webview starts below the
    // header so this always remains clickable.
    let title_w = text_width(&p, "MiBucks", bold(30.0), -0.5);
    let refresh_rect = Rect::from_center_size(
        Pos2::new(rect.left() + title_w + 28.0, rect.top() + 39.0),
        vec2(28.0, 28.0),
    );
    let id = ui.id().with("mibucks_refresh");
    let resp = ui.interact(refresh_rect, id, egui::Sense::click());
    let hover = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
    if hover > 0.004 {
        p.rect_filled(
            refresh_rect,
            cr(9.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, (hover * 20.0).round() as u8),
        );
    }
    icons::draw_icon(
        &p,
        Icon::Refresh,
        refresh_rect.center(),
        15.0,
        mix(MUTED, WHITE, hover),
    );
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        app.refresh_mibucks_embed(ui.ctx());
    }

    // Once a WebView2 child exists, never paint any loading placeholder behind
    // it. WebView2 is a native child window composited above egui, and its
    // transparent page would otherwise let the placeholder show through the
    // real TheButcherID UI (even if our visibility flag briefly lags a frame).
    #[cfg(windows)]
    if app.mibucks_embed.webview.is_some() {
        return;
    }
    if app.mibucks_embed.shown || app.mibucks_embed.ready {
        return;
    }

    let area = embed_rect_for(rect);
    fx::card(&p, area, 16.0, CARD);

    let disabled = {
        #[cfg(windows)]
        {
            crate::mibucks_webview::disabled_by_env()
        }
        #[cfg(not(windows))]
        {
            true
        }
    };
    let failed = app.mibucks_embed.failed || disabled;
    let error = app.mibucks_embed.error.clone();
    let center_x = area.center().x;

    if app.screenshot.is_some() {
        icons::draw_icon(
            &p,
            Icon::Wallet,
            Pos2::new(center_x, area.top() + area.height() * 0.34),
            30.0,
            WHITE,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.44),
            Align2::CENTER_CENTER,
            "Встроенный раздел TheButcherID",
            bold(22.0),
            INK,
            -0.3,
            area.width() - 100.0,
            None,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.51),
            Align2::CENTER_CENTER,
            "Страница MiBucks открывается напрямую из TheButcherID: баланс, управление, аналитика и история операций.",
            text(13.5),
            MUTED,
            0.02,
            area.width() - 180.0,
            Some(20.0),
        );
        return;
    }

    if failed {
        icons::draw_icon(
            &p,
            Icon::Alert,
            Pos2::new(center_x, area.top() + area.height() * 0.37),
            26.0,
            WHITE,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.46),
            Align2::CENTER_CENTER,
            "Встроенный раздел TheButcherID недоступен",
            bold(21.0),
            INK,
            -0.3,
            area.width() - 120.0,
            None,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.53),
            Align2::CENTER_CENTER,
            "Для страницы MiBucks нужен Microsoft Edge WebView2 Runtime. Установите его и перезапустите лаунчер.",
            text(13.5),
            MUTED,
            0.02,
            area.width() - 200.0,
            Some(20.0),
        );
        return;
    }

    if let Some(message) = error {
        icons::draw_icon(
            &p,
            Icon::Alert,
            Pos2::new(center_x, area.top() + area.height() * 0.33),
            26.0,
            WHITE,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.42),
            Align2::CENTER_CENTER,
            "Не удалось открыть раздел TheButcherID",
            bold(21.0),
            INK,
            -0.3,
            area.width() - 120.0,
            None,
        );
        paint_text(
            &p,
            Pos2::new(center_x, area.top() + area.height() * 0.50),
            Align2::CENTER_CENTER,
            &message,
            text(13.5),
            MUTED,
            0.02,
            area.width() - 200.0,
            Some(20.0),
        );
        let retry_rect = Rect::from_center_size(
            Pos2::new(center_x, area.top() + area.height() * 0.61),
            vec2(168.0, 40.0),
        );
        let rid = ui.id().with("mibucks_retry");
        let rresp = ui.interact(retry_rect, rid, egui::Sense::click());
        let rh = ui.ctx().animate_bool_with_time(rid.with("h"), rresp.hovered(), 0.14);
        p.rect_filled(retry_rect, cr(12.0), WHITE);
        if rh > 0.004 {
            p.rect_filled(
                retry_rect,
                cr(12.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, (rh * 52.0).round() as u8),
            );
        }
        let dark = Color32::from_rgb(15, 15, 17);
        let g = layout(&p, "Повторить", medium(13.5), dark, 0.05, f32::INFINITY, None);
        p.galley(
            Pos2::new(
                retry_rect.center().x - g.size().x * 0.5,
                retry_rect.center().y - g.size().y * 0.5 - 0.5,
            ),
            g,
            dark,
        );
        if rresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.retry_mibucks_embed(ui.ctx());
        }
        return;
    }

    icons::spinner(
        &p,
        Pos2::new(center_x, area.top() + area.height() * 0.42),
        13.0,
        2.4,
        app.time * 260.0,
        WHITE,
    );
    paint_text(
        &p,
        Pos2::new(center_x, area.top() + area.height() * 0.50),
        Align2::CENTER_CENTER,
        "Загрузка раздела TheButcherID…",
        bold(18.0),
        INK,
        -0.2,
        area.width() - 120.0,
        None,
    );
    paint_text(
        &p,
        Pos2::new(center_x, area.top() + area.height() * 0.56),
        Align2::CENTER_CENTER,
        "Баланс, управление и история операций MiBucks открываются напрямую из TheButcherID.",
        text(13.0),
        MUTED,
        0.02,
        area.width() - 200.0,
        Some(20.0),
    );
}
