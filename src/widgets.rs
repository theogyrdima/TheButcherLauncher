//! Photo-style interactive widgets: solid white buttons, dark inputs, option tiles and switches.

use crate::fx::ease_out_cubic;
use crate::icons::{self, Icon};
use crate::theme::*;
use eframe::egui::{
    self, Align2, CursorIcon, FontFamily, FontId, Margin, Pos2, Rect, Response, Sense,
    TextEdit, Ui, vec2,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
}

pub struct Button<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub variant: ButtonVariant,
    pub tracking: f32,
    pub radius: f32,
    pub font_size: f32,
}

impl<'a> Button<'a> {
    pub fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            icon: None,
            variant: ButtonVariant::Secondary,
            tracking: 0.1,
            radius: 10.0,
            font_size: 14.0,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn show(self, ui: &mut Ui, rect: Rect, time: f32) -> Response {
        let _ = time;
        let ctx = ui.ctx().clone();
        let id = ui.id().with(("button", self.id));
        let resp = ui.interact(rect, id, Sense::click());
        let hover_t = ctx.animate_bool_with_time(id.with("hov"), resp.hovered(), 0.16);
        let press_t = ctx.animate_bool_with_time(id.with("down"), resp.is_pointer_button_down_on(), 0.07);
        let r = rect.shrink(press_t * 1.3);
        let p = ui.painter().clone();
        let font = semibold(self.font_size);
        let text_color;
        let icon_color;

        match self.variant {
            ButtonVariant::Primary | ButtonVariant::Secondary => {
                // Solid opaque white pill with dark text; hover adds a translucent
                // dark overlay that darkens the button.
                p.rect_filled(r, cr(self.radius), WHITE);
                if hover_t > 0.004 {
                    p.rect_filled(
                        r,
                        cr(self.radius),
                        Color32::from_rgba_unmultiplied(0, 0, 0, (hover_t * 52.0).round() as u8),
                    );
                }
                text_color = Color32::from_rgb(13, 22, 33);
                icon_color = Color32::from_rgb(13, 22, 33);
            }
        }

        let galley = layout(&p, self.label, font, text_color, self.tracking, f32::INFINITY, None);
        let icon_size = 17.0;
        let has_icon = self.icon.is_some();
        let content_w = galley.size().x + if has_icon { icon_size + 8.0 } else { 0.0 };
        let left_bound = r.left() + 16.0;
        let right_bound = r.right() - 16.0;
        let content_left = match self.variant {
            ButtonVariant::Primary => (r.center().x - content_w * 0.5).clamp(left_bound, (right_bound - content_w).max(left_bound)),
            ButtonVariant::Secondary => (r.center().x - content_w * 0.5).clamp(left_bound, (right_bound - content_w).max(left_bound)),
        };
        if let Some(icon) = self.icon {
            icons::draw_icon(
                &p,
                icon,
                Pos2::new(content_left + icon_size * 0.5, r.center().y),
                icon_size,
                icon_color,
            );
        }
        let text_x = content_left + if has_icon { icon_size + 8.0 } else { 0.0 };
        p.galley(
            Pos2::new(text_x, r.center().y - galley.size().y * 0.5 - 0.5),
            galley,
            text_color,
        );
        if resp.clicked() {
            crate::audio::play_click();
        }
        resp.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// Flat dark input with red focus ring.
#[allow(clippy::too_many_arguments)]
pub fn text_input(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    value: &mut String,
    hint: &str,
    _time: f32,
    invalid: bool,
) -> Response {
    let id = ui.id().with(("text_input", id_salt));
    let focused = ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let focus_t = ui.ctx().animate_bool_with_time(id.with("focus"), focused, 0.16);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("hover"), hovered, 0.16);
    let p = ui.painter().clone();
    let radius = 10.0_f32.min(rect.height() * 0.5);

    // Opaque dark field with no outline; focus/hover lighten the solid fill.
    let base = if invalid {
        Color32::from_rgb(40, 19, 24)
    } else {
        Color32::from_rgb(9, 14, 21)
    };
    let fill = mix(
        base,
        mix(base, Color32::from_rgb(34, 48, 64), 0.55),
        focus_t.max(hover_t * 0.45),
    );
    p.rect_filled(rect, cr(radius), fill);

    let font = FontId::new(14.0, FontFamily::Name(Arc::from("sf_medium")));
    let inner = Rect::from_min_size(
        rect.min + vec2(1.0, 1.0),
        vec2((rect.width() - 2.0).max(10.0), (rect.height() - 2.0).max(10.0)),
    );
    let edit = TextEdit::singleline(value)
        .id(id)
        .font(font)
        .text_color(INK)
        .hint_text(egui::RichText::new(hint).font(text(14.0)).color(DIM))
        .frame(false)
        .margin(Margin::symmetric(13, 9))
        .desired_width(f32::INFINITY)
        .clip_text(true);
    ui.put(inner, edit)
}

/// Selectable option tile for "after launch" behaviour.
pub fn option_tile(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    selected: bool,
    title: &str,
    desc: &str,
) -> Response {
    let ctx = ui.ctx().clone();
    let id = ui.id().with(("option_tile", id_salt));
    let resp = ui.interact(rect, id, Sense::click());
    let hover_t = ctx.animate_bool_with_time(id.with("hov"), resp.hovered(), 0.16);
    let sel_t = ctx.animate_bool_with_time(id.with("sel"), selected, 0.22);
    let p = ui.painter().clone();
    let radius = 12.0_f32.min(rect.height() * 0.5);

    let base_fill = mix(SURFACE_2, SURFACE_3, hover_t * 0.7);
    let fill = mix(base_fill, Color32::from_rgb(48, 63, 82), sel_t);
    p.rect_filled(rect, cr(radius), fill);

    // Solid round selection dot (no outline).
    let rc = Pos2::new(rect.left() + 19.0, rect.top() + 21.0);
    let dot_col = mix(
        mix(Color32::from_rgb(52, 68, 88), Color32::from_rgb(84, 104, 128), hover_t),
        RED_HOVER,
        sel_t,
    );
    p.circle_filled(rc, 7.0, dot_col);
    if sel_t > 0.01 {
        p.circle_filled(rc, 3.2 * ease_out_cubic(sel_t), Color32::from_rgb(13, 22, 33));
    }

    paint_text(
        &p,
        Pos2::new(rect.left() + 38.0, rect.top() + 11.0),
        Align2::LEFT_TOP,
        title,
        semibold(14.0),
        mix(mix(INK_SOFT, WHITE, hover_t * 0.5), WHITE, sel_t),
        0.0,
        rect.width() - 52.0,
        None,
    );
    paint_text(
        &p,
        Pos2::new(rect.left() + 38.0, rect.top() + 31.0),
        Align2::LEFT_TOP,
        desc,
        text(11.2),
        mix(mix(DIM, MUTED, hover_t * 0.6), INK_SOFT, sel_t * 0.8),
        0.03,
        rect.width() - 52.0,
        Some(14.8),
    );
    if resp.clicked() {
        crate::audio::play_click();
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// iOS-style switch.
pub fn switch(ui: &mut Ui, rect: Rect, id_salt: &str, on: bool) -> Response {
    let ctx = ui.ctx().clone();
    let id = ui.id().with(("switch", id_salt));
    let resp = ui.interact(rect, id, Sense::click());
    let hover_t = ctx.animate_bool_with_time(id.with("hov"), resp.hovered(), 0.16);
    let on_t = ctx.animate_bool_with_time(id.with("on"), on, 0.22);
    let p = ui.painter().clone();
    let radius = rect.height() * 0.5;

    let on_fill = mix(WHITE, Color32::from_rgb(236, 242, 249), hover_t);
    let fill = mix(
        mix(SURFACE_3, Color32::from_rgb(52, 68, 86), hover_t),
        on_fill,
        on_t,
    );
    p.rect_filled(rect, cr(radius), fill);

    let knob_r = radius - 3.0;
    let kx = rect.left() + radius + ((rect.right() - rect.left()) - radius * 2.0) * ease_out_cubic(on_t);
    let kc = Pos2::new(kx, rect.center().y);
    let knob_col = mix(Color32::from_rgb(248, 249, 251), Color32::from_rgb(13, 22, 33), on_t);
    p.circle_filled(kc, knob_r, knob_col);

    if resp.clicked() {
        crate::audio::play_click();
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
