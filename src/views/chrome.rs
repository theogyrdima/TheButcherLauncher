//! Winter slate chrome: floating library sidebar, page header with winter controls and toast.

use crate::app::*;
use crate::fx::{clamp01, ease_in_out_cubic, ease_out_back, ease_out_cubic};
use crate::icons::{self, Icon};
use crate::theme::*;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, ViewportCommand, vec2,
};

// ---------------------------------------------------------------------------
// Page header (title + window buttons)
// ---------------------------------------------------------------------------

pub fn page_header(_app: &mut LauncherApp, ui: &mut Ui, rect: Rect, title: &str) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();

    paint_text(
        &p,
        Pos2::new(rect.left() + 1.0, rect.top() + 20.0),
        Align2::LEFT_TOP,
        title,
        bold(30.0),
        INK,
        -0.5,
        f32::INFINITY,
        None,
    );

    let cy = rect.top() + 41.0;

    // ---- Window buttons (plain icons on the background, no tile) ----------
    let close_rect = Rect::from_min_size(Pos2::new(rect.right() - 32.0, cy - 16.0), vec2(32.0, 32.0));
    let min_rect = Rect::from_min_size(Pos2::new(rect.right() - 70.0, cy - 16.0), vec2(32.0, 32.0));
    let close_id = ui.id().with("win_close");
    let close_resp = ui.interact(close_rect, close_id, Sense::click());
    let close_h = ctx.animate_bool_with_time(close_id.with("h"), close_resp.hovered(), 0.14);
    if close_h > 0.004 {
        p.rect_filled(close_rect, cr(9.0), Color32::from_rgba_unmultiplied(0, 0, 0, (close_h * 76.0).round() as u8));
    }
    icons::draw_icon(
        &p,
        Icon::Close,
        close_rect.center(),
        19.0,
        mix(Color32::from_rgb(208, 208, 213), Color32::from_rgb(255, 130, 130), close_h),
    );
    if close_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    let min_id = ui.id().with("win_min");
    let min_resp = ui.interact(min_rect, min_id, Sense::click());
    let min_h = ctx.animate_bool_with_time(min_id.with("h"), min_resp.hovered(), 0.14);
    if min_h > 0.004 {
        p.rect_filled(min_rect, cr(9.0), Color32::from_rgba_unmultiplied(0, 0, 0, (min_h * 76.0).round() as u8));
    }
    icons::draw_icon(
        &p,
        Icon::Minimize,
        min_rect.center(),
        16.0,
        mix(Color32::from_rgb(208, 208, 213), WHITE, min_h),
    );
    if min_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }

}

/// Paints a rounded matte-glass panel using the Home sidebar glass texture.
/// The mesh clips the texture to a rounded silhouette and samples only its
/// opaque interior, so the corners stay round without a stretched texture or
/// drop shadow.
pub fn paint_sidebar_glass_panel(
    p: &egui::Painter,
    tex: &egui::TextureHandle,
    rect: Rect,
    radius: f32,
) {
    use egui::epaint::{Mesh, Vertex};
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    p.rect_filled(rect, cr(radius), Color32::from_rgb(60, 41, 45));

    let mut pts: Vec<Pos2> = Vec::new();
    let steps = 10usize;
    let quarter = std::f32::consts::FRAC_PI_2;
    let arcs = [
        (rect.left() + r, rect.top() + r, std::f32::consts::PI, std::f32::consts::PI + quarter),
        (rect.right() - r, rect.top() + r, std::f32::consts::PI + quarter, std::f32::consts::TAU),
        (rect.right() - r, rect.bottom() - r, 0.0, quarter),
        (rect.left() + r, rect.bottom() - r, quarter, std::f32::consts::PI),
    ];
    for (cx, cy, a0, a1) in arcs {
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(Pos2::new(cx + a.cos() * r, cy + a.sin() * r));
        }
    }

    // Use the same lower-part glass tint as the sidebar at the panel's height,
    // so the colour matches the neighbouring sidebar instead of showing a
    // stretched full-height gradient. No border and no shadow.
    let (u0, u1) = (0.12_f32, 0.88_f32);
    let (v0, v1) = (0.70_f32, 0.94_f32);
    let uv_at = |pos: Pos2| {
        let tx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let ty = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        Pos2::new(u0 + tx * (u1 - u0), v0 + ty * (v1 - v0))
    };
    let mut mesh = Mesh::with_texture(tex.id());
    mesh.vertices.push(Vertex {
        pos: rect.center(),
        uv: uv_at(rect.center()),
        color: Color32::WHITE,
    });
    for pt in &pts {
        mesh.vertices.push(Vertex {
            pos: *pt,
            uv: uv_at(*pt),
            color: Color32::WHITE,
        });
    }
    let n = pts.len() as u32;
    for i in 0..n {
        let i1 = 1 + i;
        let i2 = 1 + ((i + 1) % n);
        mesh.indices.extend_from_slice(&[0, i1, i2]);
    }
    p.add(egui::Shape::mesh(mesh));
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

pub fn sidebar(app: &mut LauncherApp, ui: &mut Ui, _full: Rect) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let side = sidebar_rect();

    if app.page == Page::Home {
        // Matte-glass panel: strong Gaussian blur of the artwork behind it with the
        // dark plum tint baked into the asset (one rounded shape, clean edges).
        p.image(
            app.sidebar_glass_tex.id(),
            side,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        // Settings / Help / Account: black-and-white theme — a near-black matte glass
        // panel over the acrylic-blurred backdrop.
        p.rect_filled(side, cr(24.0), Color32::from_rgba_unmultiplied(10, 10, 12, 228));
    }

    // ---- Brand ------------------------------------------------------------
    let tile = Rect::from_min_size(Pos2::new(side.left() + 16.0, side.top() + 16.0), vec2(36.0, 36.0));
    icons::brand_tile(&p, tile, 10.0, 0.0, app.time, true);
    paint_text(
        &p,
        Pos2::new(tile.right() + 10.0, tile.top() + 12.0),
        Align2::LEFT_CENTER,
        "TheButcherLauncher",
        bold(15.0),
        INK,
        -0.2,
        f32::INFINITY,
        None,
    );

    // ---- Navigation -------------------------------------------------------
    // Only Home (MiStrike) uses the raspberry accent #BD1252; Settings,
    // MiBucks, Account and Help stay strictly black-and-white: white active
    // pill with dark content. Help is pinned to the very bottom of the sidebar.
    let home_accent = app.page == Page::Home;
    let active_fill = if home_accent { GAME_ACCENT } else { WHITE };
    let active_ink = if home_accent { WHITE } else { Color32::from_rgb(15, 15, 17) };
    let pill = Rect::from_min_size(Pos2::new(NAV_X, app.nav_y), vec2(NAV_W, NAV_H));
    let av_sum: f32 = app.nav_active.iter().sum::<f32>().clamp(0.0, 1.0);
    if av_sum > 0.01 {
        p.rect_filled(pill, cr(11.0), active_fill);
    }

    let signed_in = app.is_signed_in();
    let help_rect = nav_item_rect_for(Page::Help, signed_in);
    p.line_segment(
        [
            Pos2::new(NAV_X + 8.0, help_rect.top() - 11.0),
            Pos2::new(NAV_X + NAV_W - 8.0, help_rect.top() - 11.0),
        ],
        egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
    );

    for page in visible_pages(signed_in) {
        let idx = page.index();
        let rect = nav_item_rect_for(page, signed_in);
        let resp = ui.interact(rect, ui.id().with(("nav_item", idx)), Sense::click());
        let active = app.nav_active[idx];
        let hover = app.nav_hover[idx];
        // Translucent dark highlight when the cursor hovers a menu item.
        if hover > 0.004 {
            p.rect_filled(rect, cr(11.0), Color32::from_rgba_unmultiplied(0, 0, 0, (hover * 78.0).round() as u8));
        }
        let icon_color = mix(mix(MUTED, INK, hover * 0.6), active_ink, active);
        // Same subtle icon motion as TheButcherID: hover nudges and scales it.
        let icon_center = Pos2::new(rect.left() + 24.0 + hover * 2.0, rect.center().y);
        let icon_size = (if page == Page::Friends { 16.0 } else { 17.0 }) * (1.0 + hover * 0.06);
        if page == Page::Friends {
            crate::views::friends::draw_chat_icon(&p, icon_center, icon_size, icon_color);
        } else {
            icons::draw_icon(&p, page.icon(), icon_center, icon_size, icon_color);
        }
        let text_color = mix(
            mix(Color32::from_rgb(174, 174, 181), WHITE, hover * 0.65),
            active_ink,
            active,
        );
        paint_text(
            &p,
            Pos2::new(rect.left() + 44.0, rect.center().y + 0.5),
            Align2::LEFT_CENTER,
            page.title(),
            medium(14.2),
            text_color,
            0.1,
            f32::INFINITY,
            None,
        );
        if page == Page::Friends {
            let badge_count = app.friends.incoming_requests.len() as i64
                + app.friends.incoming_play_invites.len() as i64;
            if badge_count > 0 && app.is_signed_in() {
                let label = if badge_count > 99 {
                    "99+".to_owned()
                } else {
                    badge_count.to_string()
                };
                let w = (text_width(&p, &label, bold(10.5), 0.02) + 12.0).max(20.0);
                let pill = Rect::from_center_size(
                    Pos2::new(rect.right() - 16.0 - w * 0.5, rect.center().y),
                    vec2(w, 19.0),
                );
                p.rect_filled(pill, cr(10.0), Color32::from_rgb(240, 100, 92));
                paint_text(
                    &p,
                    pill.center() + vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    &label,
                    bold(10.5),
                    WHITE,
                    0.02,
                    f32::INFINITY,
                    None,
                );
            }
        }
        let clicked_pos = resp.interact_pointer_pos();
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.navigate_to(page, &ctx, clicked_pos);
        }
    }

}

// ---------------------------------------------------------------------------
// Toast
// ---------------------------------------------------------------------------

pub fn paint_toast(p: &egui::Painter, main: Rect, toast: &Toast, age: f32, _time: f32) {
    let in_t = clamp01(age / 0.30);
    let slide_in = (1.0 - ease_out_back(in_t)) * 34.0;
    let out_t = clamp01((age - TOAST_LIFE) / 0.35);
    let fade_out = ease_in_out_cubic(out_t);
    let alpha = clamp01(age / 0.12) * (1.0 - fade_out);
    if alpha <= 0.005 {
        return;
    }
    let font = medium(13.2);
    let text = ellipsize_end(p, &toast.text, font.clone(), 560.0);
    let tw = text_width(p, &text, font.clone(), 0.05);
    let w = (tw + 74.0).max(272.0);
    let h = 46.0;
    let y = main.top() + 18.0 - slide_in - fade_out * 16.0;
    let rect = Rect::from_min_size(Pos2::new(main.center().x - w * 0.5, y), vec2(w, h));

    // Dark translucent plum glass, same tone as the Home sidebar, with a white
    // icon and text and no coloured accent bar.
    let glass = Color32::from_rgb(28, 22, 28);
    p.rect_filled(rect, cr(13.0), with_alpha_f(glass, alpha * 0.90));

    let icon_c = Pos2::new(rect.left() + 26.0, rect.center().y);
    icons::draw_icon(p, toast.kind.icon(), icon_c, 15.0, with_alpha_f(WHITE, alpha));

    paint_text(
        p,
        Pos2::new(rect.left() + 46.0, rect.center().y - 1.0),
        Align2::LEFT_CENTER,
        &text,
        font,
        with_alpha_f(WHITE, alpha),
        0.05,
        f32::INFINITY,
        None,
    );

    let remain = (1.0 - clamp01(age / TOAST_LIFE)).max(0.0);
    if remain > 0.001 {
        let line = Rect::from_min_size(
            Pos2::new(rect.left() + 14.0, rect.bottom() - 3.0),
            vec2((w - 28.0) * remain, 2.0),
        );
        p.rect_filled(line, cr(1.0), with_alpha_f(WHITE, alpha * 0.35));
    }
}

// ---------------------------------------------------------------------------
// Game menu popup ("..." button on Home)
// ---------------------------------------------------------------------------

pub fn game_menu(app: &mut LauncherApp, ui: &mut Ui, full: Rect) {
    let t = app.game_menu_t.clamp(0.0, 1.0);
    if t <= 0.002 {
        return;
    }
    let open = app.game_menu_open;
    let eased = ease_out_cubic(t);
    let ctx = ui.ctx().clone();

    let mut menu_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(full)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    menu_ui.multiply_opacity(eased);
    let p = menu_ui.painter().clone();
    let pointer = ctx.input(|i| i.pointer.interact_pos());

    // Dim backdrop that also blocks the page underneath while the menu is open.
    let block = menu_ui.interact(full, menu_ui.id().with("game_menu_block"), Sense::click());
    p.rect_filled(
        full,
        cr(22.0),
        Color32::from_rgba_unmultiplied(8, 6, 11, (96.0 * eased).round() as u8),
    );

    let anchor_x = hero_primary_button_rect().right() + 32.0;
    let base_y = hero_primary_button_rect().bottom() + 8.0;
    let slide = (1.0 - eased) * 10.0;
    let menu_w = 318.0;
    let item_h = 38.0;
    let pad = 12.0;
    let panel_h = 214.0;

    let panel = if app.game_menu_confirm {
        let panel = Rect::from_min_size(Pos2::new(anchor_x - menu_w * 0.5, base_y + slide), vec2(menu_w, panel_h));
        // Matte-glass backdrop: blurred artwork behind the menu (same backdrop
        // blur as the sidebar on Settings/Help) + near-black tint, baked into the asset.
        p.image(
            app.menu_glass_tex.id(),
            panel,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        paint_text(
            &p,
            Pos2::new(panel.left() + 16.0, panel.top() + 16.0),
            Align2::LEFT_TOP,
            "Удалить игру?",
            semibold(15.0),
            INK,
            0.0,
            f32::INFINITY,
            None,
        );
        paint_text(
            &p,
            Pos2::new(panel.left() + 16.0, panel.top() + 46.0),
            Align2::LEFT_TOP,
            "Файлы игры будут удалены без возможности отмены.",
            text(11.2),
            Color32::from_rgb(236, 132, 140),
            0.02,
            menu_w - 32.0,
            Some(15.0),
        );
        let rows = [("gm_delete_yes", "Удалить", true), ("gm_delete_no", "Отмена", false)];
        let mut y = panel.bottom() - pad - item_h * rows.len() as f32;
        for (idx, (id, label, danger)) in rows.into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(panel.left() + 6.0, y), vec2(menu_w - 12.0, item_h));
            let (clicked, _hovered) = menu_item(&mut menu_ui, &p, r, id, label, danger, open, &ctx);
            if clicked && open {
                app.activate_game_menu_item(idx, &ctx);
                break;
            }
            y += item_h;
        }
        panel
    } else {
        let items = [
            ("gm_settings", "Настройки игры"),
            ("gm_delete", "Удалить игру"),
            ("gm_shortcut", "Добавить ярлык на рабочий стол"),
            ("gm_updates", "Проверить наличие обновлений"),
            ("gm_restore", "Восстановить"),
        ];
        let panel = Rect::from_min_size(Pos2::new(anchor_x - menu_w * 0.5, base_y + slide), vec2(menu_w, panel_h));
        // Matte-glass backdrop: blurred artwork behind the menu + near-black tint.
        p.image(
            app.menu_glass_tex.id(),
            panel,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        let mut y = panel.top() + pad;
        for (idx, (id, label)) in items.into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(panel.left() + 6.0, y), vec2(menu_w - 12.0, item_h));
            let (clicked, _hovered) = menu_item(&mut menu_ui, &p, r, id, label, false, open, &ctx);
            if clicked && open {
                app.activate_game_menu_item(idx, &ctx);
                break;
            }
            y += item_h;
        }
        panel
    };

    if open && block.clicked() {
        if let Some(pos) = pointer {
            if !panel.contains(pos) {
                app.close_game_menu();
            }
        }
    }
    ctx.request_repaint();
}

#[allow(clippy::too_many_arguments)]
fn menu_item(
    ui: &mut Ui,
    p: &egui::Painter,
    rect: Rect,
    id_salt: &str,
    label: &str,
    danger: bool,
    enabled: bool,
    ctx: &egui::Context,
) -> (bool, bool) {
    let id = ui.id().with(("gm_item", id_salt));
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = enabled && resp.hovered();
    let hov = ctx.animate_bool_with_time(id.with("h"), hovered, 0.12);
    if hov > 0.004 {
        p.rect_filled(
            rect,
            cr(8.0),
            Color32::from_rgba_unmultiplied(0, 0, 0, (hov * 96.0).round() as u8),
        );
    }
    let color = if danger {
        mix(Color32::from_rgb(255, 150, 150), Color32::from_rgb(255, 186, 186), hov)
    } else {
        mix(Color32::from_rgb(202, 206, 216), WHITE, hov)
    };
    paint_text(
        p,
        Pos2::new(rect.left() + 12.0, rect.center().y - 0.5),
        Align2::LEFT_CENTER,
        label,
        medium(13.6),
        color,
        0.05,
        f32::INFINITY,
        None,
    );
    let clicked = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    };
    (clicked, hovered)
}
