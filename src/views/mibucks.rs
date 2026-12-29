//! MiBucks - TheButcherStudios bank: balance card, account overview and
//! operation history (accruals, debits and other entries). No transfers.

use crate::app::*;
use crate::fx;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use crate::wallet::{self, BankAccount, EntryKind};
use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

const TOP_H: f32 = 232.0;
const GAP: f32 = 12.0;
const ROW_H: f32 = 54.0;

/// Fixed card rectangles on the MiBucks page (also used by the snow ledges).
pub fn card_rects() -> (Rect, Rect, Rect) {
    card_rects_for(main_area())
}

/// Same layout anchored to an arbitrary page rect (used during page transitions).
pub fn card_rects_for(page: Rect) -> (Rect, Rect, Rect) {
    let top = page.top() + 82.0;
    let bank_w = 434.0;
    let bank = Rect::from_min_size(Pos2::new(page.left(), top), vec2(bank_w, TOP_H));
    let overview = Rect::from_min_size(
        Pos2::new(bank.right() + GAP, top),
        vec2((page.width() - bank_w - GAP).max(120.0), TOP_H),
    );
    let history_top = bank.bottom() + GAP;
    let history = Rect::from_min_size(
        Pos2::new(page.left(), history_top),
        vec2(page.width(), (page.bottom() - history_top).max(120.0)),
    );
    (bank, overview, history)
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();

    chrome::page_header(app, ui, rect, "MiBucks");

    let (bank, overview, history) = card_rects_for(rect);
    let wallet = app.wallet.clone();
    let account = wallet
        .as_ref()
        .and_then(|w| app.bank.account_for(w))
        .or_else(|| {
            app.account
                .as_ref()
                .and_then(|p| app.bank.accounts.get(p.id.trim()))
        })
        .or_else(|| {
            if wallet.is_none() && app.account.is_none() {
                app.bank.accounts.get("local")
            } else {
                None
            }
        })
        .cloned();

    bank_card(app, &p, bank, wallet.as_ref(), account.as_ref());
    overview_card(app, &p, overview, account.as_ref());
    history_card(app, ui, &p, history, account.as_ref());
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

fn format_entry_time(ts: i64) -> String {
    if ts <= 0 {
        return "—".to_owned();
    }
    let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(ts as u64);
    let dt: chrono::DateTime<chrono::Local> =
        chrono::DateTime::<chrono::Utc>::from(st).with_timezone(&chrono::Local);
    dt.format("%d.%m.%Y %H:%M").to_string()
}

fn format_signed(amount: i64) -> String {
    if amount > 0 {
        format!("+{}", wallet::format_coins(amount))
    } else if amount < 0 {
        format!("−{}", wallet::format_coins(amount.abs()))
    } else {
        "0".to_owned()
    }
}

fn account_holder(app: &LauncherApp, wallet: Option<&wallet::WalletInfo>) -> String {
    if let Some(profile) = &app.account {
        if !profile.name.trim().is_empty() {
            return profile.name.trim().to_owned();
        }
        if !profile.username.trim().is_empty() {
            return format!("@{}", profile.username.trim());
        }
    }
    if let Some(w) = wallet {
        if !w.username.trim().is_empty() {
            return format!("@{}", w.username.trim());
        }
    }
    "Локальный счёт".to_owned()
}

// ---------------------------------------------------------------------------
// Bank card
// ---------------------------------------------------------------------------

fn bank_card(
    app: &LauncherApp,
    p: &egui::Painter,
    c: Rect,
    wallet: Option<&wallet::WalletInfo>,
    account: Option<&BankAccount>,
) {
    fx::card(p, c, 20.0, CARD);
    p.rect_stroke(
        c,
        cr(20.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
        StrokeKind::Inside,
    );

    // Subtle concentric arcs on the right like a premium bank card.
    let clip = p.with_clip_rect(c.shrink(1.0));
    let arc_c = Pos2::new(c.right() - 34.0, c.top() + 74.0);
    for (i, radius) in [44.0_f32, 76.0, 110.0].iter().enumerate() {
        let alpha = if i == 0 { 18 } else { 10 };
        clip.circle_stroke(
            arc_c,
            *radius,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        );
    }

    let left = c.left() + 24.0;
    let top = c.top() + 20.0;

    paint_text(
        p,
        Pos2::new(left, top),
        Align2::LEFT_TOP,
        "TheButcherStudios",
        semibold(13.6),
        WHITE,
        0.1,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(left, top + 18.0),
        Align2::LEFT_TOP,
        "MiBucks · единая валюта",
        medium(10.5),
        MUTED,
        0.08,
        f32::INFINITY,
        None,
    );

    // Brand medallion on the right.
    let badge = Pos2::new(c.right() - 38.0, top + 13.0);
    p.circle_filled(badge, 16.0, WHITE);
    icons::draw_icon(p, Icon::Wallet, badge, 16.0, INK_DARK);

    // Chip.
    let chip = Rect::from_min_size(Pos2::new(left, c.top() + 74.0), vec2(38.0, 28.0));
    p.rect_filled(chip, cr(6.0), Color32::from_rgb(220, 221, 226));
    p.rect_stroke(
        chip,
        cr(6.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 70)),
        StrokeKind::Inside,
    );
    let chip_line = Color32::from_rgba_unmultiplied(15, 15, 17, 120);
    p.line_segment(
        [
            Pos2::new(chip.left() + 12.0, chip.top() + 6.0),
            Pos2::new(chip.left() + 12.0, chip.bottom() - 6.0),
        ],
        Stroke::new(1.0_f32, chip_line),
    );
    p.line_segment(
        [
            Pos2::new(chip.right() - 12.0, chip.top() + 6.0),
            Pos2::new(chip.right() - 12.0, chip.bottom() - 6.0),
        ],
        Stroke::new(1.0_f32, chip_line),
    );
    p.line_segment(
        [
            Pos2::new(chip.left() + 6.0, chip.center().y),
            Pos2::new(chip.right() - 6.0, chip.center().y),
        ],
        Stroke::new(1.0_f32, chip_line),
    );

    // Balance.
    let coins = account
        .map(|a| a.coins)
        .or_else(|| wallet.map(|w| w.coins))
        .unwrap_or(0)
        .max(0);
    paint_text(
        p,
        Pos2::new(left, c.top() + 114.0),
        Align2::LEFT_TOP,
        "БАЛАНС",
        medium(9.8),
        MUTED,
        0.5,
        f32::INFINITY,
        None,
    );
    let amount = wallet::format_coins(coins);
    let amount_rect = paint_text(
        p,
        Pos2::new(left, c.top() + 128.0),
        Align2::LEFT_TOP,
        &amount,
        bold(38.0),
        WHITE,
        -0.5,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(amount_rect.right() + 8.0, amount_rect.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        "MiBucks",
        medium(13.2),
        MUTED,
        0.05,
        f32::INFINITY,
        None,
    );

    // Bottom row: holder (no card/account number is shown).
    let label_y = c.bottom() - 44.0;
    let holder = account_holder(app, wallet);
    paint_text(
        p,
        Pos2::new(left, label_y),
        Align2::LEFT_TOP,
        "ВЛАДЕЛЕЦ",
        medium(9.4),
        DIM,
        0.45,
        f32::INFINITY,
        None,
    );
    let holder = ellipsize_end(p, &holder, medium(12.4), c.width() - 48.0);
    paint_text(
        p,
        Pos2::new(left, label_y + 13.0),
        Align2::LEFT_TOP,
        &holder,
        medium(12.4),
        INK_SOFT,
        0.04,
        c.width() - 48.0,
        None,
    );
}

// ---------------------------------------------------------------------------
// Account overview
// ---------------------------------------------------------------------------

fn overview_card(app: &LauncherApp, p: &egui::Painter, c: Rect, account: Option<&BankAccount>) {
    fx::card(p, c, 16.0, CARD);
    card_label(p, c, Icon::Info, "Обзор счёта");

    // Monochrome account status on the right of the header.
    let status = if app.account.is_some() {
        "Счёт активен"
    } else if app.wallet.is_some() {
        "Локальный счёт"
    } else {
        "Нет данных"
    };
    let status_font = medium(11.0);
    let sw = text_width(p, status, status_font.clone(), 0.06);
    paint_text(
        p,
        Pos2::new(c.right() - 20.0, c.top() + 22.0),
        Align2::RIGHT_CENTER,
        status,
        status_font,
        if account.is_some() { INK_SOFT } else { MUTED },
        0.06,
        f32::INFINITY,
        None,
    );
    p.circle_filled(
        Pos2::new(c.right() - 20.0 - sw - 10.0, c.top() + 22.0),
        2.6,
        if account.is_some() { WHITE } else { DIM },
    );

    let (mut accrual_total, mut accrual_count) = (0i64, 0i64);
    let (mut debit_total, mut debit_count) = (0i64, 0i64);
    let mut other_count = 0i64;
    if let Some(account) = account {
        for e in &account.entries {
            match e.kind {
                EntryKind::Accrual => {
                    accrual_total += e.amount.max(0);
                    accrual_count += 1;
                }
                EntryKind::Debit => {
                    debit_total += e.amount.abs();
                    debit_count += 1;
                }
                EntryKind::Other => other_count += 1,
            }
        }
    }

    let tiles_y = c.top() + 48.0;
    let tiles_h = 76.0;
    let inner_x = c.left() + 20.0;
    let inner_w = c.width() - 40.0;
    let tile_gap = 8.0;
    let tile_w = (inner_w - tile_gap * 2.0) / 3.0;

    let stats = [
        (
            "Начисления",
            format_signed(accrual_total),
            format!("операций: {accrual_count}"),
            if accrual_count > 0 { WHITE } else { INK_SOFT },
        ),
        (
            "Списания",
            if debit_total > 0 {
                format!("−{}", wallet::format_coins(debit_total))
            } else {
                "0".to_owned()
            },
            format!("операций: {debit_count}"),
            if debit_count > 0 { WHITE } else { INK_SOFT },
        ),
        (
            "Остальное",
            other_count.to_string(),
            format!("операций: {other_count}"),
            if other_count > 0 { WHITE } else { INK_SOFT },
        ),
    ];

    for (i, (label, value, sub, value_color)) in stats.iter().enumerate() {
        let tile = Rect::from_min_size(
            Pos2::new(inner_x + i as f32 * (tile_w + tile_gap), tiles_y),
            vec2(tile_w, tiles_h),
        );
        p.rect_filled(tile, cr(12.0), Color32::from_rgb(22, 22, 25));
        p.rect_stroke(
            tile,
            cr(12.0),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 12)),
            StrokeKind::Inside,
        );
        paint_text(
            p,
            Pos2::new(tile.left() + 12.0, tile.top() + 12.0),
            Align2::LEFT_TOP,
            label,
            medium(10.5),
            MUTED,
            0.04,
            tile.width() - 24.0,
            None,
        );
        paint_text(
            p,
            Pos2::new(tile.left() + 12.0, tile.top() + 27.0),
            Align2::LEFT_TOP,
            value,
            semibold(18.0),
            *value_color,
            -0.2,
            tile.width() - 24.0,
            None,
        );
        paint_text(
            p,
            Pos2::new(tile.left() + 12.0, tile.top() + 54.0),
            Align2::LEFT_TOP,
            sub,
            text(10.2),
            DIM,
            0.04,
            tile.width() - 24.0,
            None,
        );
    }

    // Transfer-free bank note.
    let note = Rect::from_min_size(
        Pos2::new(inner_x, tiles_y + tiles_h + 10.0),
        vec2(inner_w, (c.bottom() - 18.0 - (tiles_y + tiles_h + 10.0)).max(50.0)),
    );
    p.rect_filled(note, cr(12.0), Color32::from_rgb(21, 21, 24));
    p.rect_stroke(
        note,
        cr(12.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
        StrokeKind::Inside,
    );
    icons::draw_icon(
        p,
        Icon::Info,
        Pos2::new(note.left() + 24.0, note.top() + 21.0),
        15.0,
        WHITE,
    );
    paint_text(
        p,
        Pos2::new(note.left() + 44.0, note.top() + 21.0),
        Align2::LEFT_CENTER,
        "Переводы между счетами не выполняются",
        medium(12.2),
        WHITE,
        0.04,
        note.width() - 58.0,
        None,
    );
    paint_text(
        p,
        Pos2::new(note.left() + 24.0, note.top() + 40.0),
        Align2::LEFT_TOP,
        "MiBucks — единая валюта всех сервисов TheButcherStudios.\nБаланс и история операций обновляются автоматически.",
        text(10.8),
        Color32::from_rgb(156, 158, 165),
        0.03,
        note.width() - 48.0,
        Some(14.8),
    );
}

// ---------------------------------------------------------------------------
// History
// ---------------------------------------------------------------------------

fn history_card(
    app: &mut LauncherApp,
    ui: &mut Ui,
    p: &egui::Painter,
    c: Rect,
    account: Option<&BankAccount>,
) {
    let ctx = ui.ctx().clone();
    fx::card(p, c, 16.0, CARD);
    card_label(p, c, Icon::History, "История операций");

    // Filter tabs on the right.
    let tab_font = medium(11.6);
    let mut tab_widths = Vec::with_capacity(BankFilter::ALL.len());
    for filter in BankFilter::ALL {
        let tw = text_width(p, filter.label(), tab_font.clone(), 0.04);
        tab_widths.push((tw + 24.0).max(52.0));
    }
    let gap = 4.0;
    let total_w: f32 =
        tab_widths.iter().sum::<f32>() + gap * (BankFilter::ALL.len().saturating_sub(1)) as f32;
    let mut tx = c.right() - 20.0 - total_w;
    let tab_y = c.top() + 10.0;
    for (i, filter) in BankFilter::ALL.into_iter().enumerate() {
        let w = tab_widths[i];
        let rect = Rect::from_min_size(Pos2::new(tx, tab_y), vec2(w, 26.0));
        let id = ui.id().with(("bank_filter", i));
        let resp = ui.interact(rect, id, Sense::click());
        let hov = ctx.animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
        let active = app.bank_filter == filter;
        if active {
            p.rect_filled(rect, cr(9.0), WHITE);
            if hov > 0.004 {
                p.rect_filled(
                    rect,
                    cr(9.0),
                    Color32::from_rgba_unmultiplied(0, 0, 0, (hov * 30.0).round() as u8),
                );
            }
        } else if hov > 0.004 {
            p.rect_filled(
                rect,
                cr(9.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, (hov * 16.0).round() as u8),
            );
        }
        paint_text(
            p,
            rect.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            filter.label(),
            tab_font.clone(),
            if active {
                Color32::from_rgb(15, 15, 17)
            } else {
                mix(MUTED, WHITE, hov)
            },
            0.04,
            f32::INFINITY,
            None,
        );
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !active {
            app.bank_filter = filter;
            app.bank_scroll = 0.0;
        }
        tx += w + gap;
    }

    p.line_segment(
        [
            Pos2::new(c.left() + 20.0, c.top() + 46.0),
            Pos2::new(c.right() - 20.0, c.top() + 46.0),
        ],
        Stroke::new(1.0_f32, with_alpha(WHITE, 14)),
    );

    let list = Rect::from_min_max(
        Pos2::new(c.left() + 14.0, c.top() + 54.0),
        Pos2::new(c.right() - 14.0, c.bottom() - 12.0),
    );

    let items: Vec<wallet::LedgerEntry> = account
        .map(|a| {
            a.entries
                .iter()
                .filter(|e| app.bank_filter.matches(e.kind))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let content_h = items.len() as f32 * ROW_H;
    let max_scroll = (content_h - list.height()).max(0.0);
    let pointer_in_list = ui.rect_contains_pointer(list);
    if max_scroll > 0.0 && pointer_in_list {
        let delta = ui.input(|i| i.raw_scroll_delta.y);
        if delta.abs() > 0.0 {
            app.bank_scroll = (app.bank_scroll - delta).clamp(0.0, max_scroll);
        }
    }
    app.bank_scroll = app.bank_scroll.clamp(0.0, max_scroll);

    if items.is_empty() {
        empty_state(app, p, list);
    } else {
        let clip = p.with_clip_rect(list);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let scroll = app.bank_scroll;
        for (idx, e) in items.iter().enumerate() {
            let y = list.top() - scroll + idx as f32 * ROW_H;
            let row = Rect::from_min_size(Pos2::new(list.left(), y), vec2(list.width(), ROW_H - 2.0));
            if row.bottom() < list.top() - 4.0 || row.top() > list.bottom() + 4.0 {
                continue;
            }
            let hovered = pointer.map(|pos| pos.y >= list.top() && pos.y <= list.bottom() && row.contains(pos)).unwrap_or(false);
            if hovered {
                clip.rect_filled(row, cr(10.0), Color32::from_rgba_unmultiplied(255, 255, 255, 7));
            }

            let (icon, icon_color) = match e.kind {
                EntryKind::Accrual => (Icon::ArrowDownLeft, WHITE),
                EntryKind::Debit => (Icon::ArrowUpRight, INK_SOFT),
                EntryKind::Other => (Icon::History, INK_SOFT),
            };
            let disc = Pos2::new(row.left() + 26.0, row.center().y);
            clip.circle_filled(disc, 15.0, Color32::from_rgb(23, 23, 27));
            clip.circle_stroke(
                disc,
                15.0,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
            );
            icons::draw_icon(&clip, icon, disc, 14.0, icon_color);

            let title_color = match e.kind {
                EntryKind::Accrual => WHITE,
                _ => INK_SOFT,
            };
            paint_text(
                &clip,
                Pos2::new(row.left() + 52.0, row.top() + 19.0),
                Align2::LEFT_CENTER,
                &e.title,
                medium(12.8),
                title_color,
                0.04,
                row.width() - 52.0 - 140.0,
                None,
            );
            let right_amt = format_signed(e.amount);
            let right_color = match e.kind {
                EntryKind::Accrual => WHITE,
                EntryKind::Debit => INK_SOFT,
                EntryKind::Other => MUTED,
            };
            paint_text(
                &clip,
                Pos2::new(row.right() - 12.0, row.top() + 19.0),
                Align2::RIGHT_CENTER,
                &right_amt,
                semibold(13.4),
                right_color,
                0.02,
                f32::INFINITY,
                None,
            );
            paint_text(
                &clip,
                Pos2::new(row.right() - 12.0, row.top() + 37.0),
                Align2::RIGHT_CENTER,
                &format!("Баланс: {}", wallet::format_coins(e.balance_after)),
                text(10.4),
                DIM,
                0.04,
                f32::INFINITY,
                None,
            );
            let subtitle = format!("{} · {}", format_entry_time(e.at), e.detail);
            let subtitle = ellipsize_end(&clip, &subtitle, text(10.8), row.width() - 52.0 - 140.0);
            paint_text(
                &clip,
                Pos2::new(row.left() + 52.0, row.top() + 37.0),
                Align2::LEFT_CENTER,
                &subtitle,
                text(10.8),
                MUTED,
                0.03,
                row.width() - 52.0 - 140.0,
                None,
            );
            clip.line_segment(
                [
                    Pos2::new(row.left() + 52.0, row.bottom()),
                    Pos2::new(row.right() - 12.0, row.bottom()),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 8)),
            );
        }

        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                Pos2::new(c.right() - 7.0, list.top() + 2.0),
                vec2(3.0, (list.height() - 4.0).max(10.0)),
            );
            p.rect_filled(track, cr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 14));
            let thumb_h = ((list.height() * list.height()) / content_h.max(1.0)).max(26.0).min(track.height());
            let thumb_y = track.top()
                + (app.bank_scroll / max_scroll) * (track.height() - thumb_h);
            p.rect_filled(
                Rect::from_min_size(Pos2::new(track.left(), thumb_y), vec2(track.width(), thumb_h)),
                cr(2.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 76),
            );
        }
    }
}

fn empty_state(app: &LauncherApp, p: &egui::Painter, list: Rect) {
    let (title, desc) = match app.bank_filter {
        BankFilter::Accrual => (
            "Начислений пока нет",
            "Заработайте MiBucks в MiStrike — начисление появится здесь автоматически.",
        ),
        BankFilter::Debit => (
            "Списаний пока нет",
            "Покупки скинов и другие траты в сервисах TheButcherStudios появятся здесь автоматически.",
        ),
        BankFilter::Other => (
            "Прочих операций нет",
            "Открытие счёта, смена скинов и синхронизация баланса появятся здесь.",
        ),
        BankFilter::All => (
            "Операций пока нет",
            if app.wallet.is_some() {
                "Запустите MiStrike — баланс и новые операции обновятся автоматически."
            } else {
                "Запустите MiStrike — баланс и история операций появятся автоматически."
            },
        ),
    };
    let center = list.center();
    let disc = Pos2::new(center.x, center.y - 34.0);
    p.circle_filled(disc, 22.0, Color32::from_rgb(23, 23, 27));
    p.circle_stroke(
        disc,
        22.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
    );
    let icon = match app.bank_filter {
        BankFilter::Accrual => Icon::ArrowDownLeft,
        BankFilter::Debit => Icon::ArrowUpRight,
        BankFilter::Other => Icon::History,
        BankFilter::All => Icon::Wallet,
    };
    icons::draw_icon(p, icon, disc, 19.0, INK_SOFT);
    paint_text(
        p,
        Pos2::new(center.x, center.y + 6.0),
        Align2::CENTER_CENTER,
        title,
        semibold(14.0),
        INK,
        0.0,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(center.x, center.y + 28.0),
        Align2::CENTER_TOP,
        desc,
        text(11.4),
        MUTED,
        0.04,
        360.0,
        Some(16.5),
    );
}
