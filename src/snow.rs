//! Snow that settles on interface ledges and can be swept away with the cursor.
//!
//! Each ledge stores a snow thickness per 2 px column. Rendering stamps
//! overlapping rounded puffs along the panel's top edge (following rounded
//! corners), which gives a soft wavy snow cap instead of a hard polygon.

use crate::app::{main_area, Page};
use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2, vec2};
use std::f32::consts::TAU;

const STEP: f32 = 2.0;
/// Thickness gained per second while snow keeps falling.
const FALL_RATE: f32 = 0.60;
const WIPE_RADIUS: f32 = 22.0;
const SWEEP_ABOVE: f32 = 18.0;
const SWEEP_BELOW: f32 = 11.0;

/// A horizontal top edge of an interface panel that can hold settled snow.
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    pub radius: f32,
}

/// Ledges of the current page (top edges of the dark panels only).
/// `tag_pill` is the measured rect of the "Продолжить игру" pill on Home.
pub fn ledges_for(page: Page, tag_pill: Option<Rect>, hide_account_main_snow: bool) -> Vec<Ledge> {
    if page == Page::Home {
        // Home: snow settles on the tag pill and the launch button — each ledge
        // matches the element's real rounded rect. (The top strip belongs to the
        // garland, so the sidebar stays free of snow.)
        let mut out: Vec<Ledge> = Vec::new();
        if let Some(tag) = tag_pill {
            out.push(Ledge {
                x0: tag.left(),
                x1: tag.right(),
                y: tag.top(),
                radius: 14.0,
            });
        }
        let cta = crate::app::hero_primary_button_rect();
        out.push(Ledge {
            x0: cta.left(),
            x1: cta.right(),
            y: cta.top(),
            radius: 22.0,
        });
        return out;
    }
    let mut out: Vec<Ledge> = Vec::new();
    let m = main_area();
    match page {
        Page::Home => {}
        Page::Settings => {
            // Mirrors the card geometry in views/settings.rs.
            let x0 = m.left();
            let x1 = m.right();
            let c1_top = m.top() + 82.0;
            let c2_top = c1_top + 126.0 + 10.0;
            let c3_top = c2_top + 104.0 + 10.0;
            out.push(Ledge { x0, x1, y: c1_top, radius: 16.0 });
            out.push(Ledge { x0, x1, y: c2_top, radius: 16.0 });
            out.push(Ledge { x0, x1, y: c3_top, radius: 16.0 });
            out.push(Ledge { x0, x1, y: c3_top + 122.0 + 10.0, radius: 16.0 });
            // Option tiles inside the "after launch" card.
            let tile_w = (m.width() - 40.0 - 20.0) / 3.0;
            let tiles_y = c3_top + 36.0;
            for i in 0..3 {
                let tx = x0 + 20.0 + i as f32 * (tile_w + 10.0);
                out.push(Ledge {
                    x0: tx,
                    x1: tx + tile_w,
                    y: tiles_y,
                    radius: 12.0,
                });
            }
        }
        Page::Help => {
            // Mirrors the card geometry in views/help.rs.
            let top = m.top() + 82.0;
            let left_w = 546.0;
            out.push(Ledge {
                x0: m.left(),
                x1: m.left() + left_w,
                y: top,
                radius: 16.0,
            });
            let right_x = m.left() + left_w + 16.0;
            out.push(Ledge {
                x0: right_x,
                x1: m.right(),
                y: top,
                radius: 16.0,
            });
            out.push(Ledge {
                x0: right_x,
                x1: m.right(),
                y: top + crate::views::help::hotkeys_card_height() + 14.0,
                radius: 16.0,
            });
        }
        Page::MiBucks => {
            // Mirrors the three cards in views/mibucks.rs.
            let (bank, overview, history) = crate::views::mibucks::card_rects();
            out.push(Ledge {
                x0: bank.left(),
                x1: bank.right(),
                y: bank.top(),
                radius: 20.0,
            });
            out.push(Ledge {
                x0: overview.left(),
                x1: overview.right(),
                y: overview.top(),
                radius: 16.0,
            });
            out.push(Ledge {
                x0: history.left(),
                x1: history.right(),
                y: history.top(),
                radius: 16.0,
            });
        }
        Page::Account => {
            // Mirrors the two cards in views/account.rs. The signed-in profile
            // card (HTML TheButcherID card / loading placeholder) stays
            // snow-free; only the progress card keeps its snow ledge.
            let (main, aux) = crate::views::account::card_rects();
            if !hide_account_main_snow {
                out.push(Ledge {
                    x0: main.left(),
                    x1: main.right(),
                    y: main.top(),
                    radius: 22.0,
                });
            }
            out.push(Ledge {
                x0: aux.left(),
                x1: aux.right(),
                y: aux.top(),
                radius: 16.0,
            });
        }
    }
    out
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    x = (x >> 22) ^ x;
    (x as f64 / (u32::MAX as f64 + 1.0)) as f32
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Y coordinate of the panel's rounded top edge at a given X.
fn surface_y(ledge: &Ledge, x: f32) -> f32 {
    let r = ledge.radius.max(0.0);
    if r <= 0.0 {
        return ledge.y;
    }
    if x < ledge.x0 + r {
        let dx = (ledge.x0 + r - x).clamp(0.0, r);
        ledge.y + r - (r * r - dx * dx).max(0.0).sqrt()
    } else if x > ledge.x1 - r {
        let dx = (x - (ledge.x1 - r)).clamp(0.0, r);
        ledge.y + r - (r * r - dx * dx).max(0.0).sqrt()
    } else {
        ledge.y
    }
}

struct LedgeState {
    ledge: Ledge,
    active: bool,
    depth: Vec<f32>,
    max_depth: Vec<f32>,
}

impl LedgeState {
    fn new(ledge: Ledge, seed: u32) -> Self {
        let cols = (((ledge.x1 - ledge.x0) / STEP).ceil() as usize + 1).max(2);
        let width = (ledge.x1 - ledge.x0).max(1.0);

        // Slow, smooth waves that make the cap silhouette undulate.
        let wl1 = 118.0 + 64.0 * hash01(seed ^ 0x27D4_EB2F);
        let wl2 = 52.0 + 28.0 * hash01(seed ^ 0x1656_67B1);
        let wl3 = 24.0 + 12.0 * hash01(seed ^ 0xD3A2_646C);
        let ph1 = hash01(seed ^ 0x9E37_79B9) * TAU;
        let ph2 = hash01(seed.wrapping_mul(3) ^ 0x85EB_CA6B) * TAU;
        let ph3 = hash01(seed.wrapping_mul(7) ^ 0xC2B2_AE35) * TAU;

        // A few soft snow lumps resting along the ledge.
        let mut piles = [(0.0_f32, 0.0_f32, 0.0_f32); 3];
        for (k, p) in piles.iter_mut().enumerate() {
            let h1 = hash01(seed.wrapping_add(k as u32 * 97 + 3));
            let h2 = hash01(seed.wrapping_add(k as u32 * 53 + 11));
            let h3 = hash01(seed.wrapping_add(k as u32 * 29 + 19));
            p.0 = (0.10 + 0.80 * h1) * width;
            p.1 = 26.0 + 34.0 * h2;
            p.2 = 1.6 + 2.2 * h3;
        }

        let mut max_depth = Vec::with_capacity(cols);
        let mut depth = Vec::with_capacity(cols);
        for i in 0..cols {
            let lx = i as f32 * STEP;
            let wave = 1.55 * ((lx / wl1) * TAU + ph1).sin()
                + 1.05 * ((lx / wl2) * TAU + ph2).sin()
                + 0.55 * ((lx / wl3) * TAU + ph3).sin();
            let mut cap = 4.3 + wave;
            for &(c, w, h) in piles.iter() {
                let q = (lx - c) / w;
                cap += h * (-q * q * 2.2).exp();
            }
            let cap = cap.clamp(1.1, 11.5);
            max_depth.push(cap);
            // Arrive with a light dusting already lying on the ledge.
            depth.push(cap * (0.62 + 0.10 * ((lx / 170.0) * TAU + ph1).sin()));
        }
        Self {
            ledge,
            active: true,
            depth,
            max_depth,
        }
    }
}

struct Crumb {
    pos: Pos2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
}

pub struct SnowSystem {
    ledges: Vec<LedgeState>,
    crumbs: Vec<Crumb>,
    last_pointer: Option<Pos2>,
    rng: u32,
}

impl SnowSystem {
    pub fn new() -> Self {
        Self {
            ledges: Vec::new(),
            crumbs: Vec::new(),
            last_pointer: None,
            rng: 0x51F0_9A3C,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    /// Keeps snow depth for ledges that stay on screen, adds newly visible ones.
    pub fn sync(&mut self, desired: &[Ledge]) {
        for l in &mut self.ledges {
            l.active = false;
        }
        for &d in desired {
            let found = self.ledges.iter_mut().find(|l| {
                (l.ledge.x0 - d.x0).abs() < 1.0
                    && (l.ledge.x1 - d.x1).abs() < 1.0
                    && (l.ledge.y - d.y).abs() < 1.0
            });
            if let Some(l) = found {
                l.active = true;
            } else {
                let seed = self.ledges.len() as u32 * 17 + (d.y as u32) * 7 + (d.x0 as u32);
                self.ledges.push(LedgeState::new(d, seed));
            }
        }
    }

    pub fn update(&mut self, dt: f32, pointer: Option<Pos2>) {
        // Snow keeps falling and settles on the ledges.
        for l in self.ledges.iter_mut().filter(|l| l.active) {
            for i in 0..l.depth.len() {
                let cap = l.max_depth[i];
                if l.depth[i] < cap {
                    let grow = FALL_RATE * dt * (0.75 + 0.5 * hash01(i as u32));
                    l.depth[i] = (l.depth[i] + grow).min(cap);
                }
            }
        }

        // Sweeping the snow away with the cursor.
        if let Some(pos) = pointer {
            if let Some(prev) = self.last_pointer {
                let delta = pos - prev;
                let moved = delta.length();
                if moved > 0.4 && moved < 450.0 {
                    let steps = (moved / 5.0).ceil().max(1.0) as usize;
                    let dir = delta / moved;
                    for s in 1..=steps {
                        let p = prev + delta * (s as f32 / steps as f32);
                        self.sweep_at(p, dir);
                    }
                }
            }
            self.last_pointer = Some(pos);
        } else {
            self.last_pointer = None;
        }

        // Loose snow crumbs brushed off the ledges.
        for c in &mut self.crumbs {
            c.vel.y += 520.0 * dt;
            c.vel.x *= (1.0 - 0.8 * dt).max(0.0);
            c.pos += c.vel * dt;
            c.life -= dt;
        }
        self.crumbs.retain(|c| c.life > 0.0);
    }

    fn sweep_at(&mut self, p: Pos2, dir: Vec2) {
        let mut brushed: Vec<(Pos2, f32)> = Vec::new();
        for l in &mut self.ledges {
            if !l.active {
                continue;
            }
            let y = l.ledge.y;
            if p.x < l.ledge.x0 - WIPE_RADIUS
                || p.x > l.ledge.x1 + WIPE_RADIUS
                || p.y < y - SWEEP_ABOVE
                || p.y > y + SWEEP_BELOW
            {
                continue;
            }
            let n = l.depth.len();
            let i0 = (((p.x - WIPE_RADIUS - l.ledge.x0) / STEP).floor() as i32).max(0) as usize;
            let i1 = (((p.x + WIPE_RADIUS - l.ledge.x0) / STEP).ceil() as i32)
                .min(n as i32 - 1)
                .max(0) as usize;
            let mut removed = 0.0;
            for i in i0..=i1 {
                let x = l.ledge.x0 + i as f32 * STEP;
                let dx = (x - p.x).abs();
                let fall = 1.0 - smoothstep(WIPE_RADIUS * 0.35, WIPE_RADIUS, dx);
                let old = l.depth[i];
                let new = (old - fall * 1.9).max(0.0);
                if new < old {
                    removed += old - new;
                    l.depth[i] = new;
                }
            }
            if removed > 0.15 {
                brushed.push((Pos2::new(p.x, y), removed));
            }
        }
        for (pos, removed) in brushed {
            let count = ((removed * 1.2).ceil() as usize).clamp(1, 3);
            for _ in 0..count {
                let r1 = self.next_rand();
                let r2 = self.next_rand();
                let r3 = self.next_rand();
                let life = 0.35 + r3 * 0.45;
                self.crumbs.push(Crumb {
                    pos: Pos2::new(pos.x + (r1 - 0.5) * 26.0, pos.y - 1.5 - r3 * 2.0),
                    vel: vec2(
                        dir.x * (40.0 + 90.0 * r1) + (r2 - 0.5) * 56.0,
                        -25.0 - 60.0 * r3,
                    ),
                    life,
                    max_life: life,
                    size: 1.1 + 1.8 * r2,
                });
            }
        }
        if self.crumbs.len() > 160 {
            let extra = self.crumbs.len() - 160;
            self.crumbs.drain(0..extra);
        }
    }

    pub fn paint(&self, p: &Painter, clip: Rect) {
        let sp = p.with_clip_rect(clip);
        let body = Color32::from_rgb(222, 234, 248);
        let crest = Color32::from_rgb(250, 252, 255);

        for l in self.ledges.iter().filter(|l| l.active) {
            let n = l.depth.len();
            let taper_len = l.ledge.radius + 4.0;
            let mut d = Vec::with_capacity(n);
            let mut sy = Vec::with_capacity(n);
            for i in 0..n {
                let x = l.ledge.x0 + i as f32 * STEP;
                let edge = (x - l.ledge.x0).min(l.ledge.x1 - x);
                let taper = smoothstep(0.0, taper_len, edge);
                d.push(l.depth[i] * taper);
                sy.push(surface_y(&l.ledge, x));
            }

            // Body: overlapping rounded puffs make a continuous wavy snow cap
            // that hugs the rounded corners of the panel.
            for i in 0..n {
                if d[i] <= 0.2 {
                    continue;
                }
                let x = l.ledge.x0 + i as f32 * STEP;
                let r = d[i] * 0.55 + 0.25;
                let c = Pos2::new(x, sy[i] - d[i] * 0.40);
                sp.circle_filled(c, r, body);
            }

            // Bright powder crest along the top of the cap.
            for i in 0..n {
                if d[i] <= 0.7 {
                    continue;
                }
                let x = l.ledge.x0 + i as f32 * STEP;
                let r = (d[i] * 0.27).clamp(0.3, 2.1);
                let c = Pos2::new(x, sy[i] - d[i] * 0.67);
                sp.circle_filled(c, r, crest);
            }
        }

        for c in &self.crumbs {
            let t = (c.life / c.max_life).clamp(0.0, 1.0);
            let a = (t.powf(0.65) * 245.0) as u8;
            sp.circle_filled(c.pos, c.size, Color32::from_rgba_unmultiplied(240, 246, 252, a));
        }
    }
}
