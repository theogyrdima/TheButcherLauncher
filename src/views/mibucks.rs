//! MiBucks - single TheButcherStudios currency: balance, services
//! (TheButcherID card shop, GRAM Tracker Block Blast) and activity history.

use crate::app::*;
use crate::fx::{self, ease_out_cubic};
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::views::chrome;
use crate::wallet::{self, BankAccount, EntryKind, LedgerEntry, SERVICE_ID};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2,
};

const TOP_H: f32 = 232.0;
const GAP: f32 = 12.0;
const ROW_H: f32 = 56.0;

/// Fixed card rectangles on the MiBucks page (also used by the snow ledges).
pub fn card_rects() -> (Rect, Rect, Rect) {
    card_rects_for(main_area())
}

/// Same layout anchored to an arbitrary page rect (used during page transitions).
pub fn card_rects_for(page: Rect) -> (Rect, Rect, Rect) {
    let top = page.top() + 82.0;
    let bank_w = 434.0;
    let balance = Rect::from_min_size(Pos2::new(page.left(), top), vec2(bank_w, TOP_H));
    let services = Rect::from_min_size(
        Pos2::new(balance.right() + GAP, top),
        vec2((page.width() - bank_w - GAP).max(120.0), TOP_H),
    );
    let history_top = balance.bottom() + GAP;
    let history = Rect::from_min_size(
        Pos2::new(page.left(), history_top),
        vec2(page.width(), (page.bottom() - history_top).max(120.0)),
    );
    (balance, services, history)
}

fn fade(color: Color32, alpha: f32) -> Color32 {
    let a = (color.a() as f32 * alpha.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(lerp_f32(a.left(), b.left(), t), lerp_f32(a.top(), b.top(), t)),
        Pos2::new(
            lerp_f32(a.right(), b.right(), t),
            lerp_f32(a.bottom(), b.bottom(), t),
        ),
    )
}

fn resolve_account<'a>(
    app: &'a LauncherApp,
    wallet: Option<&wallet::WalletInfo>,
) -> Option<&'a BankAccount> {
    wallet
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
}

pub fn show(app: &mut LauncherApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();

    chrome::page_header(app, ui, rect, "MiBucks");

    let (balance_rect, services_rect, history_rect) = card_rects_for(rect);
    let wallet = app.wallet.clone();
    let account = resolve_account(app, wallet.as_ref()).cloned();

    // Smooth balance count-up / update animation.
    let target = account
        .as_ref()
        .map(|a| a.coins)
        .or_else(|| wallet.as_ref().map(|w| w.coins))
        .unwrap_or(0)
        .max(0) as f32;
    if app.screenshot.is_some() {
        app.bank_balance_shown = target;
        app.bank_filter_anim = app.bank_filter.index() as f32;
        app.bank_list_anim = 1.0;
        app.bank_scroll = app.bank_scroll_target;
    } else {
        let k = 1.0 - (-app.dt * 9.0).exp();
        app.bank_balance_shown += (target - app.bank_balance_shown) * k;
        if (target - app.bank_balance_shown).abs() < 0.6 {
            app.bank_balance_shown = target;
        }
    }

    balance_card(app, &p, balance_rect, wallet.as_ref(), account.as_ref());
    analytics_card(app, &p, services_rect, account.as_ref());
    history_card(app, ui, &p, history_rect, account.as_ref());
}

fn card_label(p: &egui::Painter, card: Rect, icon: Icon, text: &str) {
    icons::draw_icon(
        p,
        icon,
        Pos2::new(card.left() + 28.0, card.top() + 22.0),
        13.0,
        RED_BRIGHT,
    );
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

fn amount_label(amount: i64) -> String {
    if amount > 0 {
        format!("+{} MiBucks", wallet::format_coins(amount))
    } else if amount < 0 {
        format!("−{} MiBucks", wallet::format_coins(amount.abs()))
    } else {
        "0 MiBucks".to_owned()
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
    "Локальный кошелёк".to_owned()
}

// ---------------------------------------------------------------------------
// Balance card
// ---------------------------------------------------------------------------

fn balance_card(
    app: &LauncherApp,
    p: &egui::Painter,
    c: Rect,
    wallet: Option<&wallet::WalletInfo>,
    account: Option<&BankAccount>,
) {
    fx::card(p, c, 20.0, CARD);
    let pulse = app.bank_balance_pulse.clamp(0.0, 1.0);
    let border_alpha = (18.0 + pulse * 44.0).round() as u8;
    p.rect_stroke(
        c,
        cr(20.0),
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, border_alpha),
        ),
        StrokeKind::Inside,
    );

    let left = c.left() + 24.0;
    let tile = Rect::from_min_size(Pos2::new(left, c.top() + 22.0), vec2(38.0, 38.0));
    p.rect_filled(tile, cr(11.0), Color32::from_rgb(23, 23, 27));
    p.rect_stroke(
        tile,
        cr(11.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
        StrokeKind::Inside,
    );
    icons::draw_icon(p, Icon::Wallet, tile.center(), 19.0, WHITE);
    paint_text(
        p,
        Pos2::new(tile.right() + 12.0, tile.top() + 11.0),
        Align2::LEFT_CENTER,
        "Кошелёк MiBucks",
        semibold(15.4),
        WHITE,
        -0.1,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(tile.right() + 12.0, tile.top() + 28.0),
        Align2::LEFT_CENTER,
        "Единая валюта TheButcherStudios",
        medium(11.0),
        MUTED,
        0.04,
        f32::INFINITY,
        None,
    );

    let holder = account_holder(app, wallet);
    let holder_font = medium(11.8);
    let hw = text_width(p, &holder, holder_font.clone(), 0.04);
    paint_text(
        p,
        Pos2::new(c.right() - 24.0, tile.center().y),
        Align2::RIGHT_CENTER,
        &holder,
        holder_font,
        INK_SOFT,
        0.04,
        f32::INFINITY,
        None,
    );
    icons::draw_icon(
        p,
        Icon::Account,
        Pos2::new(c.right() - 24.0 - hw - 11.0, tile.center().y),
        13.0,
        MUTED,
    );

    paint_text(
        p,
        Pos2::new(left, c.top() + 92.0),
        Align2::LEFT_TOP,
        "ДОСТУПНО",
        medium(9.8),
        MUTED,
        0.5,
        f32::INFINITY,
        None,
    );
    let coins = account
        .map(|a| a.coins)
        .or_else(|| wallet.map(|w| w.coins))
        .unwrap_or(0)
        .max(0);
    let shown = if app.screenshot.is_some() {
        coins
    } else {
        app.bank_balance_shown.round().max(0.0) as i64
    };
    let amount = wallet::format_coins(shown);
    let amount_rect = paint_text(
        p,
        Pos2::new(left, c.top() + 106.0),
        Align2::LEFT_TOP,
        &amount,
        bold(42.0),
        WHITE,
        -0.6,
        f32::INFINITY,
        None,
    );
    paint_text(
        p,
        Pos2::new(amount_rect.right() + 10.0, amount_rect.bottom() - 9.0),
        Align2::LEFT_BOTTOM,
        "MiBucks",
        medium(14.0),
        MUTED,
        0.04,
        f32::INFINITY,
        None,
    );

    let status_y = c.bottom() - 27.0;
    let (status, active) = if app.account.is_some() {
        ("Синхронизируется с TheButcherID", true)
    } else if wallet.is_some() {
        ("Локальный кошелёк MiStrike", true)
    } else {
        ("Нет данных о балансе", false)
    };
    p.circle_filled(
        Pos2::new(left + 4.0, status_y),
        2.6,
        if active { WHITE } else { DIM },
    );
    paint_text(
        p,
        Pos2::new(left + 14.0, status_y - 0.5),
        Align2::LEFT_CENTER,
        status,
        text(10.8),
        MUTED,
        0.04,
        f32::INFINITY,
        None,
    );
}

// ---------------------------------------------------------------------------
// Analytics card (income / expenses + 7-day chart)
// ---------------------------------------------------------------------------

fn analytics_card(
    app: &LauncherApp,
    p: &egui::Painter,
    c: Rect,
    account: Option<&BankAccount>,
) {
    fx::card(p, c, 16.0, CARD);
    card_label(p, c, Icon::Chart, "Аналитика");
    paint_text(
        p,
        Pos2::new(c.right() - 20.0, c.top() + 22.0),
        Align2::RIGHT_CENTER,
        "Доходы и расходы",
        medium(10.8),
        MUTED,
        0.06,
        f32::INFINITY,
        None,
    );

    let (mut income, mut income_count, mut expense, mut expense_count) = (0i64, 0i64, 0i64, 0i64);
    if let Some(account) = account {
        for e in &account.entries {
            match e.kind {
                EntryKind::Accrual if e.amount > 0 => {
                    income += e.amount;
                    income_count += 1;
                }
                EntryKind::Debit => {
                    expense += e.amount.abs();
                    expense_count += 1;
                }
                _ => {}
            }
        }
    }

    let inner_x = c.left() + 20.0;
    let inner_w = c.width() - 40.0;
    let tile_gap = 8.0;
    let tile_w = (inner_w - tile_gap) / 2.0;
    let tile_y = c.top() + 46.0;
    let tile_h = 56.0;
    let tiles = [
        (
            "Доходы",
            format!("+{}", wallet::format_coins(income)),
            format!("начислений: {income_count}"),
            WHITE,
        ),
        (
            "Расходы",
            if expense > 0 {
                format!("−{}", wallet::format_coins(expense))
            } else {
                "0".to_owned()
            },
            format!("списаний: {expense_count}"),
            INK_SOFT,
        ),
    ];
    for (i, (label, value, count, color)) in tiles.iter().enumerate() {
        let tile = Rect::from_min_size(
            Pos2::new(inner_x + i as f32 * (tile_w + tile_gap), tile_y),
            vec2(tile_w, tile_h),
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
            Pos2::new(tile.left() + 12.0, tile.top() + 16.0),
            Align2::LEFT_CENTER,
            label,
            medium(10.6),
            MUTED,
            0.04,
            f32::INFINITY,
            None,
        );
        paint_text(
            p,
            Pos2::new(tile.right() - 12.0, tile.top() + 16.0),
            Align2::RIGHT_CENTER,
            count,
            text(10.0),
            DIM,
            0.03,
            f32::INFINITY,
            None,
        );
        paint_text(
            p,
            Pos2::new(tile.left() + 12.0, tile.top() + 38.0),
            Align2::LEFT_CENTER,
            value,
            semibold(17.0),
            *color,
            -0.1,
            tile.width() - 24.0,
            None,
        );
    }

    let chart_title_y = c.top() + 114.0;
    paint_text(
        p,
        Pos2::new(inner_x, chart_title_y),
        Align2::LEFT_CENTER,
        "Последние 7 дней",
        medium(10.5),
        MUTED,
        0.04,
        f32::INFINITY,
        None,
    );
    let legend = [
        ("расходы", Color32::from_rgb(124, 126, 134)),
        ("доходы", WHITE),
    ];
    let mut lx = c.right() - 20.0;
    for (label, color) in legend {
        paint_text(
            p,
            Pos2::new(lx, chart_title_y),
            Align2::RIGHT_CENTER,
            label,
            text(10.0),
            DIM,
            0.03,
            f32::INFINITY,
            None,
        );
        let w = text_width(p, label, text(10.0), 0.03);
        p.circle_filled(Pos2::new(lx - w - 8.0, chart_title_y), 2.4, color);
        lx -= w + 24.0;
    }

    // Last 7 local days (oldest -> today).
    let today = chrono::Local::now().date_naive();
    let mut days = [(0i64, 0i64); 7];
    if let Some(account) = account {
        for e in &account.entries {
            let Some(dt) = chrono::DateTime::from_timestamp(e.at, 0) else {
                continue;
            };
            let date = dt.with_timezone(&chrono::Local).date_naive();
            let diff = (today - date).num_days();
            if !(0..7).contains(&diff) {
                continue;
            }
            let idx = (6 - diff) as usize;
            match e.kind {
                EntryKind::Accrual => days[idx].0 += e.amount.max(0),
                EntryKind::Debit => days[idx].1 += e.amount.abs(),
                EntryKind::Other => {}
            }
        }
    }
    let max_val = days
        .iter()
        .map(|(inc, exp)| (*inc).max(*exp))
        .max()
        .unwrap_or(0)
        .max(1);

    let plot_top = c.top() + 128.0;
    let baseline = c.bottom() - 30.0;
    let plot_h = (baseline - plot_top).max(20.0);
    let anim = if app.screenshot.is_some() {
        1.0
    } else {
        app.bank_chart_anim.clamp(0.0, 1.0)
    };
    let eased = ease_out_cubic(anim);
    p.line_segment(
        [
            Pos2::new(inner_x, baseline),
            Pos2::new(inner_x + inner_w, baseline),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
    );

    let slot_w = inner_w / 7.0;
    let bar_w = 10.0;
    let bar_gap = 4.0;
    let expense_color = Color32::from_rgb(124, 126, 134);
    for i in 0..7 {
        let date = today - chrono::Duration::days((6 - i as i64) as i64);
        let cx = inner_x + slot_w * (i as f32 + 0.5);
        let (inc, exp) = days[i];
        let h_inc = if inc > 0 {
            ((inc as f32 / max_val as f32) * (plot_h - 6.0)).max(3.0) * eased
        } else {
            0.0
        };
        let h_exp = if exp > 0 {
            ((exp as f32 / max_val as f32) * (plot_h - 6.0)).max(3.0) * eased
        } else {
            0.0
        };
        let inc_x = cx - bar_gap * 0.5 - bar_w;
        let exp_x = cx + bar_gap * 0.5;
        if h_inc > 0.4 {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(inc_x, baseline - h_inc), vec2(bar_w, h_inc)),
                cr(3.0),
                WHITE,
            );
        }
        if h_exp > 0.4 {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(exp_x, baseline - h_exp), vec2(bar_w, h_exp)),
                cr(3.0),
                expense_color,
            );
        }
        let is_today = i == 6;
        paint_text(
            p,
            Pos2::new(cx, c.bottom() - 16.0),
            Align2::CENTER_CENTER,
            &date.format("%d").to_string(),
            medium(if is_today { 10.0 } else { 9.6 }),
            if is_today { WHITE } else { DIM },
            0.04,
            f32::INFINITY,
            None,
        );
    }
}

// ---------------------------------------------------------------------------
// Activity history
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

    // Filter tabs with a smoothly sliding white pill.
    let tab_font = medium(11.6);
    let mut widths = Vec::with_capacity(BankFilter::ALL.len());
    for filter in BankFilter::ALL {
        let tw = text_width(p, filter.label(), tab_font.clone(), 0.04);
        widths.push((tw + 24.0).max(52.0));
    }
    let gap = 4.0;
    let total_w: f32 =
        widths.iter().sum::<f32>() + gap * (BankFilter::ALL.len().saturating_sub(1)) as f32;
    let mut tx = c.right() - 20.0 - total_w;
    let tab_y = c.top() + 10.0;
    let mut tab_rects = [Rect::ZERO; 4];
    for (i, w) in widths.iter().enumerate() {
        tab_rects[i] = Rect::from_min_size(Pos2::new(tx, tab_y), vec2(*w, 26.0));
        tx += *w + gap;
    }

    let selected = app.bank_filter.index();
    let anim = if app.screenshot.is_some() {
        selected as f32
    } else {
        app.bank_filter_anim.clamp(0.0, 3.0)
    };
    let i0 = anim.floor() as usize;
    let i1 = anim.ceil() as usize;
    let frac = anim - anim.floor();
    let pill_rect = lerp_rect(tab_rects[i0], tab_rects[i1], frac);

    for (i, filter) in BankFilter::ALL.into_iter().enumerate() {
        let rect = tab_rects[i];
        let id = ui.id().with(("bank_filter", i));
        let resp = ui.interact(rect, id, Sense::click());
        let hov = ctx.animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
        if hov > 0.004 && (anim - i as f32).abs() > 0.5 {
            p.rect_filled(
                rect,
                cr(9.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, (hov * 14.0).round() as u8),
            );
        }
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && selected != i {
            app.bank_filter = filter;
            app.bank_scroll = 0.0;
            app.bank_scroll_target = 0.0;
            app.bank_list_anim = 0.0;
        }
    }

    p.rect_filled(pill_rect, cr(9.0), WHITE);

    for (i, filter) in BankFilter::ALL.into_iter().enumerate() {
        let rect = tab_rects[i];
        let id = ui.id().with(("bank_filter", i));
        let hov = ctx.animate_bool_with_time(id.with("h"), ui.rect_contains_pointer(rect), 0.14);
        let act = (1.0 - (anim - i as f32).abs()).clamp(0.0, 1.0);
        let inactive = mix(MUTED, WHITE, hov * 0.85);
        let text_color = mix(inactive, Color32::from_rgb(15, 15, 17), act);
        paint_text(
            p,
            rect.center() + vec2(0.0, -0.5),
            Align2::CENTER_CENTER,
            filter.label(),
            tab_font.clone(),
            text_color,
            0.04,
            f32::INFINITY,
            None,
        );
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

    let items: Vec<LedgerEntry> = account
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
            app.bank_scroll_target = (app.bank_scroll_target - delta).clamp(0.0, max_scroll);
        }
    }
    app.bank_scroll_target = app.bank_scroll_target.clamp(0.0, max_scroll);
    if app.screenshot.is_some() {
        app.bank_scroll = app.bank_scroll_target;
    } else {
        let k = 1.0 - (-app.dt * 16.0).exp();
        app.bank_scroll += (app.bank_scroll_target - app.bank_scroll) * k;
        if (app.bank_scroll_target - app.bank_scroll).abs() < 0.2 {
            app.bank_scroll = app.bank_scroll_target;
        }
    }
    app.bank_scroll = app.bank_scroll.clamp(0.0, max_scroll);

    let list_anim = if app.screenshot.is_some() {
        1.0
    } else {
        app.bank_list_anim.clamp(0.0, 1.0)
    };

    if items.is_empty() {
        empty_state(app, p, list, ease_out_cubic(list_anim));
    } else {
        let clip = p.with_clip_rect(list);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let scroll = app.bank_scroll;
        for (idx, e) in items.iter().enumerate() {
            let delay = (idx as f32 * 0.045).min(0.36);
            let local = ((list_anim - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let eased = ease_out_cubic(local);
            if eased <= 0.002 {
                continue;
            }
            let base_y = list.top() - scroll + idx as f32 * ROW_H;
            let row_y = base_y + (1.0 - eased) * 12.0;
            let row = Rect::from_min_size(Pos2::new(list.left(), row_y), vec2(list.width(), ROW_H - 2.0));
            if row.bottom() < list.top() - 14.0 || row.top() > list.bottom() + 14.0 {
                continue;
            }
            let hit = Rect::from_min_size(Pos2::new(list.left(), base_y), vec2(list.width(), ROW_H - 2.0));
            let hovered = pointer
                .map(|pos| pos.y >= list.top() && pos.y <= list.bottom() && hit.contains(pos))
                .unwrap_or(false);
            let hv = if app.screenshot.is_some() {
                0.0
            } else {
                ctx.animate_bool_with_time(ui.id().with(("bank_row_hover", e.id)), hovered, 0.14)
            };
            if hv > 0.004 {
                clip.rect_filled(
                    row,
                    cr(10.0),
                    fade(Color32::from_rgba_unmultiplied(255, 255, 255, 9), hv * eased),
                );
            }

            let (icon, icon_color) = match e.kind {
                EntryKind::Accrual => (Icon::ArrowDownLeft, WHITE),
                EntryKind::Debit => (Icon::ArrowUpRight, INK_SOFT),
                EntryKind::Other => (Icon::History, INK_SOFT),
            };
            let disc = Pos2::new(row.left() + 26.0, row.center().y);
            clip.circle_filled(disc, 15.0, fade(Color32::from_rgb(23, 23, 27), eased));
            clip.circle_stroke(
                disc,
                15.0,
                Stroke::new(
                    1.0_f32,
                    fade(Color32::from_rgba_unmultiplied(255, 255, 255, 16), eased),
                ),
            );
            icons::draw_icon(&clip, icon, disc, 14.0, fade(icon_color, eased));

            let title_color = match e.kind {
                EntryKind::Accrual => WHITE,
                _ => INK_SOFT,
            };
            let text_right_pad = 138.0;
            let text_w = row.width() - 52.0 - text_right_pad;
            paint_text(
                &clip,
                Pos2::new(row.left() + 52.0, row.top() + 19.0),
                Align2::LEFT_CENTER,
                &e.title,
                medium(13.2),
                fade(title_color, eased),
                0.03,
                text_w,
                None,
            );
            let right_color = match e.kind {
                EntryKind::Accrual => WHITE,
                EntryKind::Debit => INK_SOFT,
                EntryKind::Other => MUTED,
            };
            let right = amount_label(e.amount);
            paint_text(
                &clip,
                Pos2::new(row.right() - 12.0, row.top() + 19.0),
                Align2::RIGHT_CENTER,
                &right,
                semibold(13.2),
                fade(right_color, eased),
                0.0,
                f32::INFINITY,
                None,
            );

            let mut subtitle = String::new();
            let service = if e.service.trim().is_empty() {
                SERVICE_ID
            } else {
                e.service.trim()
            };
            subtitle.push_str(service);
            if !e.detail.trim().is_empty() {
                subtitle.push_str(" · ");
                subtitle.push_str(e.detail.trim());
            }
            let when = format_entry_time(e.at);
            subtitle.push_str(" · ");
            subtitle.push_str(&when);
            let subtitle = ellipsize_end(&clip, &subtitle, text(10.9), text_w);
            paint_text(
                &clip,
                Pos2::new(row.left() + 52.0, row.top() + 38.0),
                Align2::LEFT_CENTER,
                &subtitle,
                text(10.9),
                fade(MUTED, eased),
                0.02,
                text_w,
                None,
            );
            clip.line_segment(
                [
                    Pos2::new(row.left() + 52.0, row.bottom()),
                    Pos2::new(row.right() - 12.0, row.bottom()),
                ],
                Stroke::new(
                    1.0_f32,
                    fade(Color32::from_rgba_unmultiplied(255, 255, 255, 8), eased),
                ),
            );
        }

        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                Pos2::new(c.right() - 7.0, list.top() + 2.0),
                vec2(3.0, (list.height() - 4.0).max(10.0)),
            );
            p.rect_filled(
                track,
                cr(2.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            );
            let thumb_h = ((list.height() * list.height()) / content_h.max(1.0))
                .max(26.0)
                .min(track.height());
            let thumb_y =
                track.top() + (app.bank_scroll / max_scroll) * (track.height() - thumb_h);
            p.rect_filled(
                Rect::from_min_size(Pos2::new(track.left(), thumb_y), vec2(track.width(), thumb_h)),
                cr(2.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 76),
            );
        }
    }
}

fn empty_state(app: &LauncherApp, p: &egui::Painter, list: Rect, alpha: f32) {
    if alpha <= 0.002 {
        return;
    }
    let (title, desc) = match app.bank_filter {
        BankFilter::Accrual => (
            "Начислений пока нет",
            "Сыграйте в Block Blast в GRAM Tracker или заработайте MiBucks в MiStrike — награды появятся здесь автоматически.",
        ),
        BankFilter::Debit => (
            "Списаний пока нет",
            "Покупки карточек в TheButcherID и траты в MiStrike появятся здесь автоматически.",
        ),
        BankFilter::Other => (
            "Прочих операций нет",
            "Смена скинов и обновления баланса появятся здесь автоматически.",
        ),
        BankFilter::All => (
            "Операций пока нет",
            "Начисления и списания появятся здесь автоматически: награды Block Blast из GRAM Tracker и покупки карточек в TheButcherID.",
        ),
    };
    let center = list.center();
    let disc = Pos2::new(center.x, center.y - 34.0 + (1.0 - alpha) * 8.0);
    p.circle_filled(disc, 22.0, fade(Color32::from_rgb(23, 23, 27), alpha));
    p.circle_stroke(
        disc,
        22.0,
        Stroke::new(
            1.0_f32,
            fade(Color32::from_rgba_unmultiplied(255, 255, 255, 16), alpha),
        ),
    );
    let icon = match app.bank_filter {
        BankFilter::Accrual => Icon::ArrowDownLeft,
        BankFilter::Debit => Icon::ArrowUpRight,
        BankFilter::Other => Icon::History,
        BankFilter::All => Icon::Wallet,
    };
    icons::draw_icon(p, icon, disc, 19.0, fade(INK_SOFT, alpha));
    paint_text(
        p,
        Pos2::new(center.x, center.y + 6.0),
        Align2::CENTER_CENTER,
        title,
        semibold(14.0),
        fade(INK, alpha),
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
        fade(MUTED, alpha),
        0.04,
        400.0,
        Some(16.5),
    );
}
