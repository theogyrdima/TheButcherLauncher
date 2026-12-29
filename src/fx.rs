//! Visual feedback helpers: snow, garland, sparks, ripples and sheen.

use crate::theme::*;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Easing & math
// ---------------------------------------------------------------------------

#[inline]
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

#[inline]
pub fn ease_out_quint(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(5)
}

#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn hash01(mut n: u32) -> f32 {
    n = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    n = ((n >> ((n >> 28) + 4)) ^ n).wrapping_mul(277_803_737);
    n = (n >> 22) ^ n;
    (n as f64 / (u32::MAX as f64 + 1.0)) as f32
}

fn hash2(a: u32, b: u32) -> f32 {
    hash01(a.wrapping_mul(1_973) ^ b.wrapping_mul(92_737) ^ 0x9E37_79B9)
}

/// Flat opaque card without an outline.
pub fn card(p: &Painter, rect: Rect, radius: f32, fill: Color32) {
    p.rect_filled(rect, cr(radius), fill);
}

// ---------------------------------------------------------------------------
// Snow
// ---------------------------------------------------------------------------

/// Snow season: November 1 through January 31 inclusive. After January 31
/// snow (both falling flakes and settled caps) turns off until next November.
pub fn snow_active_on(month: u32, day: u32) -> bool {
    matches!(month, 11 | 12) || (month == 1 && (1..=31).contains(&day))
}

/// Whether snow should be active right now (local calendar date).
pub fn snow_active_now() -> bool {
    use chrono::Datelike;
    let now = chrono::Local::now();
    snow_active_on(now.month(), now.day())
}

pub fn paint_snow(p: &Painter, clip_rect: Rect, time: f32, holiday: bool) {
    if !holiday {
        return;
    }
    let sp = p.with_clip_rect(clip_rect);
    let w = clip_rect.width();
    let h = clip_rect.height();
    let count = 34u32;
    for i in 0..count {
        let s = 500 + i * 13;
        let h1 = hash2(s, 3);
        let h2 = hash2(s, 7);
        let h3 = hash2(s, 11);
        let h4 = hash2(s, 17);
        let h5 = hash2(s, 23);
        let speed = 16.0 + 30.0 * h3;
        let fall = ((h2 + time * speed / h) % 1.0 + 1.0) % 1.0;
        let y = clip_rect.top() - 8.0 + fall * (h + 16.0);
        let sway = (time * (0.3 + h4 * 0.5) + h1 * TAU).sin() * (8.0 + 14.0 * h4);
        let drift = time * (2.0 + 4.0 * h5);
        let x = clip_rect.left() + (((h1 * w + sway + drift) % w) + w) % w;
        let r = 0.8 + 1.8 * h5 * h5;
        let tw = 0.65 + 0.35 * (time * (0.6 + h4) + h1 * TAU).sin();
        let a = ((26.0 + 46.0 * h4) * tw) as u8;
        sp.circle_filled(Pos2::new(x, y), r, with_alpha(Color32::from_rgb(232, 242, 252), a));
    }
}

// ---------------------------------------------------------------------------
// Festive garland
// ---------------------------------------------------------------------------

/// Festive garland matching the reference: a thin grey wire sagging in
/// repeating swags across the whole width, dark sockets and glossy oval bulbs
/// (red, amber, green, cyan, blue, violet, pink, warm white) that periodically
/// dim and flash with a very subtle glow.
#[allow(clippy::too_many_arguments)]
pub fn paint_garland(
    p: &Painter,
    start: Pos2,
    end: Pos2,
    sag: f32,
    bulbs: usize,
    time: f32,
    clip: Rect,
    intensity: f32,
) {
    if bulbs == 0 || intensity <= 0.01 {
        return;
    }
    let gp = p.with_clip_rect(clip);
    let per_swag = 5usize;
    let swags = (bulbs / per_swag).max(1);
    let span = end.x - start.x;
    let swag_w = span / swags as f32;
    let base_y = start.y;

    let curve = |s: usize, t: f32| -> Pos2 {
        let u = (s as f32 + t) / swags as f32;
        Pos2::new(
            start.x + (s as f32 + t) * swag_w,
            base_y + (end.y - start.y) * u + sag * 4.0 * t * (1.0 - t),
        )
    };

    // Thin grey wire: one sagging arc per swag.
    let wire_color = Color32::from_rgb(198, 206, 216);
    for s in 0..swags {
        let mut pts = Vec::with_capacity(25);
        for i in 0..=24 {
            pts.push(curve(s, i as f32 / 24.0));
        }
        gp.add(Shape::line(pts, Stroke::new(1.25_f32, wire_color)));
    }

    // Small dark clips at the peaks where the swags meet.
    for s in 0..=swags {
        let u = s as f32 / swags as f32;
        let pt = Pos2::new(start.x + s as f32 * swag_w, base_y + (end.y - start.y) * u);
        gp.circle_filled(pt, 1.3, Color32::from_rgb(32, 36, 46));
        gp.circle_filled(pt + vec2(-0.4, -0.4), 0.5, Color32::from_rgb(170, 180, 194));
    }

    // Bulb palette from the reference: red, amber, green, cyan, blue, violet,
    // pink and warm white.
    let colors = [
        Color32::from_rgb(255, 72, 72),
        Color32::from_rgb(255, 182, 66),
        Color32::from_rgb(64, 214, 142),
        Color32::from_rgb(74, 202, 234),
        Color32::from_rgb(88, 132, 255),
        Color32::from_rgb(166, 104, 255),
        Color32::from_rgb(255, 105, 168),
        Color32::from_rgb(255, 238, 204),
    ];

    let rx = 3.15_f32;
    let ry = 4.4_f32;
    let drop = 0.9_f32;
    let mut index = 0usize;
    for s in 0..swags {
        for k in 0..per_swag {
            if index >= bulbs {
                break;
            }
            let t = (k as f32 + 0.5) / per_swag as f32;
            let anchor = curve(s, t);
            let col = colors[index % colors.len()];
            let phase = index as f32 * 1.37 + 0.6;

            // Periodic blinking: slow breathing per bulb plus occasional bright flashes.
            let breathe = 0.5 + 0.5 * (time * (0.9 + (index % 3) as f32 * 0.27) + phase).sin();
            let flash_phase = ((time * (1.25 + (index % 5) as f32 * 0.11) + phase * 1.9) % 1.0 + 1.0) % 1.0;
            let flash = (1.0 - (flash_phase * 2.0 - 1.0).abs()).powf(6.0);
            let level = ((0.30 + 0.42 * breathe + 0.50 * flash).clamp(0.0, 1.0) * intensity).clamp(0.0, 1.0);

            // Short drop wire + dark socket.
            gp.line_segment(
                [anchor, anchor + vec2(0.0, drop)],
                Stroke::new(0.9_f32, Color32::from_rgb(72, 80, 94)),
            );
            gp.rect_filled(
                Rect::from_center_size(anchor + vec2(0.0, drop + 0.8), vec2(3.4, 2.4)),
                cr(0.9),
                Color32::from_rgb(28, 32, 42),
            );

            let center = anchor + vec2(0.0, drop + 1.9 + ry * 0.84);
            let bulb_col = mix(
                Color32::from_rgb(40, 44, 56),
                mix(col, WHITE, 0.16 * level),
                0.32 + 0.68 * level,
            );

            // Very subtle glow around lit bulbs.
            if level > 0.05 {
                gp.add(Shape::ellipse_filled(
                    center,
                    vec2(rx + 2.2, ry + 2.2),
                    with_alpha(col, (level * 16.0) as u8),
                ));
                gp.add(Shape::ellipse_filled(
                    center,
                    vec2(rx + 1.0, ry + 1.0),
                    with_alpha(col, (level * 22.0) as u8),
                ));
            }

            // Glossy oval bulb: body, bright core and small highlight.
            gp.add(Shape::ellipse_filled(center, vec2(rx, ry), bulb_col));
            gp.add(Shape::ellipse_filled(
                center + vec2(-0.2, -0.8),
                vec2(rx * 0.52, ry * 0.56),
                with_alpha(mix(bulb_col, WHITE, 0.45), (70.0 + 140.0 * level) as u8),
            ));
            gp.circle_filled(
                center + vec2(-0.95, -1.95),
                0.8,
                with_alpha(WHITE, (110.0 + 110.0 * level) as u8),
            );
            index += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Click sparks + ripples + sheen
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Spark {
    pub pos: Pos2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: Color32,
    pub gravity: f32,
}

#[derive(Clone, Debug)]
pub struct Ripple {
    pub pos: Pos2,
    pub age: f32,
    pub max_age: f32,
    pub color: Color32,
    pub max_radius: f32,
    pub width: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_burst(
    sparks: &mut Vec<Spark>,
    origin: Pos2,
    color: Color32,
    count: usize,
    power: f32,
    seed: u32,
) {
    for i in 0..count {
        let angle = hash2(seed + i as u32, 11) * TAU;
        let speed = power * (0.35 + 0.85 * hash2(seed + i as u32, 23).powf(0.7));
        let dir = vec2(angle.cos(), angle.sin() * 0.82 - 0.28);
        let max_life = 0.42 + 0.55 * hash2(seed + i as u32, 37);
        let tint = if hash2(seed + i as u32, 41) > 0.72 { WHITE } else { color };
        sparks.push(Spark {
            pos: origin + vec2(angle.cos(), angle.sin()) * 3.0,
            vel: dir * speed,
            life: max_life,
            max_life,
            size: 1.2 + 2.2 * hash2(seed + i as u32, 53),
            color: tint,
            gravity: 520.0,
        });
    }
}

pub fn spawn_ripple(
    ripples: &mut Vec<Ripple>,
    pos: Pos2,
    color: Color32,
    max_radius: f32,
    max_age: f32,
    width: f32,
) {
    ripples.push(Ripple {
        pos,
        age: 0.0,
        max_age,
        color,
        max_radius,
        width,
    });
}

pub fn update_effects(sparks: &mut Vec<Spark>, ripples: &mut Vec<Ripple>, dt: f32) {
    for s in sparks.iter_mut() {
        s.life -= dt;
        s.vel.y += s.gravity * dt;
        s.vel *= (1.0 - 1.4 * dt).max(0.0);
        s.pos += s.vel * dt;
    }
    sparks.retain(|s| s.life > 0.0);
    for r in ripples.iter_mut() {
        r.age += dt;
    }
    ripples.retain(|r| r.age < r.max_age);
}

pub fn paint_effects(p: &Painter, sparks: &[Spark], ripples: &[Ripple]) {
    for r in ripples {
        let t = clamp01(r.age / r.max_age);
        let e = ease_out_quint(t);
        let radius = r.max_radius * e + 2.0;
        let alpha = (1.0 - t).powf(1.7);
        p.circle_filled(r.pos, radius, with_alpha_f(r.color, alpha * 0.035));
        p.circle_stroke(
            r.pos,
            radius,
            Stroke::new((r.width * (1.0 - t) + 0.6).max(0.6), with_alpha_f(r.color, alpha * 0.8)),
        );
    }
    for s in sparks {
        let life = clamp01(s.life / s.max_life);
        let alpha = life.powf(1.35);
        let tail = s.pos - s.vel * 0.032;
        p.line_segment(
            [tail, s.pos],
            Stroke::new((s.size * 0.9).max(1.0), with_alpha_f(s.color, alpha * 0.5)),
        );
        p.circle_filled(s.pos, s.size * 2.6, with_alpha_f(s.color, alpha * 0.10));
        p.circle_filled(s.pos, s.size * life.sqrt().max(0.25), with_alpha_f(s.color, alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_runs_through_january_31_inclusive() {
        assert!(snow_active_on(11, 1));
        assert!(snow_active_on(12, 31));
        assert!(snow_active_on(1, 1));
        assert!(snow_active_on(1, 31));
        assert!(!snow_active_on(2, 1));
        assert!(!snow_active_on(10, 31));
    }
}
