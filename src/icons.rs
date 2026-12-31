//! Icon set rendered from open-source SVGs (Lucide + Simple Icons Discord) into a single atlas.

use crate::theme::*;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, vec2};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Settings,
    Help,
    Play,
    Folder,
    Refresh,
    Reset,
    Search,
    Check,
    Alert,
    Info,
    Close,
    Minimize,
    /// Present in the icon atlas for stable indices; not used in the current UI.
    #[allow(dead_code)]
    ArrowRight,
    /// Present in the icon atlas for stable indices; not used in the current UI.
    #[allow(dead_code)]
    ChevronRight,
    External,
    Snowflake,
    Sparkle,
    Gamepad,
    More,
    Discord,
    Account,
    LogOut,
    Google,
    Telegram,
    Download,
    Wallet,
    History,
    ArrowDownLeft,
    ArrowUpRight,
    Chart,
    Monitor,
    Users,
}

const ICON_COUNT: usize = 33;
const CELL_PX: f32 = 64.0;

thread_local! {
    static ATLAS: RefCell<Option<TextureHandle>> = const { RefCell::new(None) };
    static APP_LOGO: RefCell<Option<TextureHandle>> = const { RefCell::new(None) };
}

fn icon_index(icon: Icon) -> usize {
    match icon {
        Icon::Home => 0,
        Icon::Settings => 1,
        Icon::Help => 2,
        Icon::Play => 3,
        Icon::Folder => 4,
        Icon::Refresh => 5,
        Icon::Reset => 6,
        Icon::Search => 7,
        Icon::Check => 8,
        Icon::Alert => 9,
        Icon::Info => 10,
        Icon::Close => 11,
        Icon::Minimize => 12,
        Icon::ArrowRight => 13,
        Icon::ChevronRight => 14,
        Icon::External => 15,
        Icon::Snowflake => 16,
        Icon::Sparkle => 17,
        Icon::Gamepad => 18,
        Icon::More => 19,
        Icon::Discord => 20,
        Icon::Account => 21,
        Icon::LogOut => 22,
        Icon::Google => 23,
        Icon::Telegram => 24,
        Icon::Download => 25,
        Icon::Wallet => 26,
        Icon::History => 27,
        Icon::ArrowDownLeft => 28,
        Icon::ArrowUpRight => 29,
        Icon::Chart => 30,
        Icon::Monitor => 31,
        Icon::Users => 32,
    }
}

/// Registers the icon atlas texture. Call once after creating the egui context.
pub fn init_icons(ctx: &egui::Context) {
    let img = image::load_from_memory(include_bytes!("../assets/icons.png"))
        .expect("embedded icon atlas must decode")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let handle = ctx.load_texture("icon-atlas", color_image, TextureOptions::LINEAR);
    ATLAS.with(|cell| {
        *cell.borrow_mut() = Some(handle);
    });

    // Application icon (same artwork as the exe / taskbar icon and app icon).
    let logo = image::load_from_memory(include_bytes!("../assets/icon_256.png"))
        .expect("embedded application icon must decode")
        .to_rgba8();
    let logo_size = [logo.width() as usize, logo.height() as usize];
    let logo_image = egui::ColorImage::from_rgba_unmultiplied(logo_size, logo.as_raw());
    let logo_handle = ctx.load_texture("app-icon", logo_image, TextureOptions::LINEAR);
    APP_LOGO.with(|cell| {
        *cell.borrow_mut() = Some(logo_handle);
    });
}

/// Draw a navigation icon centred at `center`, tinted with `color`.
/// Home / Settings / MiBucks / Account use the exact Lucide SVG paths from
/// TheButcherID's sidebar (lucide-react); the remaining icons use the atlas.
pub fn draw_icon(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    match icon {
        Icon::Home => {
            draw_layout_grid(p, center, size, color);
            return;
        }
        Icon::Settings => {
            draw_settings2(p, center, size, color);
            return;
        }
        Icon::Wallet => {
            draw_wallet(p, center, size, color);
            return;
        }
        Icon::Account => {
            draw_user_round(p, center, size, color);
            return;
        }
        _ => {}
    }
    let idx = icon_index(icon) as f32;
    let uv = Rect::from_min_max(
        Pos2::new(idx / ICON_COUNT as f32, 0.0),
        Pos2::new((idx + 1.0) / ICON_COUNT as f32, 1.0),
    );
    let rect = Rect::from_center_size(center, vec2(size, size));
    ATLAS.with(|cell| {
        if let Some(tex) = cell.borrow().as_ref() {
            p.image(tex.id(), rect, uv, color);
        }
    });
    let _ = CELL_PX;
}

// ---------------------------------------------------------------------------
// Lucide icons used by TheButcherID's own sidebar
// ---------------------------------------------------------------------------

struct Lucide {
    center: Pos2,
    scale: f32,
    color: Color32,
}

impl Lucide {
    fn new(center: Pos2, size: f32, color: Color32) -> Self {
        Self { center, scale: size / 24.0, color }
    }

    fn pt(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.center.x + (x - 12.0) * self.scale,
            self.center.y + (y - 12.0) * self.scale,
        )
    }

    fn stroke(&self) -> Stroke {
        // Same strokeWidth={1.8} as the site's navigation icons.
        Stroke::new((1.8 * self.scale).max(0.6), self.color)
    }

    fn line(&self, p: &Painter, points: &[(f32, f32)]) {
        self.path(p, points, false);
    }

    fn path(&self, p: &Painter, points: &[(f32, f32)], closed: bool) {
        let pts: Vec<Pos2> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        if closed {
            p.add(egui::Shape::closed_line(pts, self.stroke()));
        } else {
            p.add(egui::Shape::line(pts, self.stroke()));
        }
    }

    fn circle(&self, p: &Painter, cx: f32, cy: f32, r: f32) {
        p.circle_stroke(self.pt(cx, cy), r * self.scale, self.stroke());
    }

    fn rect(&self, p: &Painter, x: f32, y: f32, w: f32, h: f32, rx: f32) {
        p.rect_stroke(
            Rect::from_min_size(self.pt(x, y), vec2(w * self.scale, h * self.scale)),
            cr(rx * self.scale),
            self.stroke(),
            StrokeKind::Middle,
        );
    }
}

fn line_to(points: &mut Vec<(f32, f32)>, x: f32, y: f32) {
    points.push((x, y));
}

#[allow(clippy::too_many_arguments)]
fn arc_to(
    points: &mut Vec<(f32, f32)>,
    end: (f32, f32),
    rx: f32,
    ry: f32,
    rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
) {
    let Some(&start) = points.last() else { return };
    let arc = svg_arc_points(start, end, rx, ry, rotation_deg, large_arc, sweep);
    points.extend(arc.into_iter().skip(1));
}

/// Endpoint-to-centre elliptical arc conversion for the Lucide SVG paths.
fn svg_arc_points(
    start: (f32, f32),
    end: (f32, f32),
    rx: f32,
    ry: f32,
    rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
) -> Vec<(f32, f32)> {
    let (x1, y1) = start;
    let (x2, y2) = end;
    if (x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6 {
        return vec![start];
    }
    if rx.abs() < 1e-6 || ry.abs() < 1e-6 {
        return vec![start, end];
    }
    let mut rx = rx.abs();
    let mut ry = ry.abs();
    let phi = rotation_deg.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (x1 - x2) * 0.5;
    let dy = (y1 - y2) * 0.5;
    let x1p = cp * dx + sp * dy;
    let y1p = -sp * dx + cp * dy;
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        let k = lambda.sqrt();
        rx *= k;
        ry *= k;
    }
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-12);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (x1 + x2) * 0.5;
    let cy = sp * cxp + cp * cyp + (y1 + y2) * 0.5;
    let theta1 = ((y1p - cyp) / ry).atan2((x1p - cxp) / rx);
    let mut delta = ((-y1p - cyp) / ry).atan2((-x1p - cxp) / rx) - theta1;
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let steps = (delta.abs() / (std::f32::consts::PI / 18.0)).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = theta1 + delta * i as f32 / steps as f32;
            let (sa, ca) = a.sin_cos();
            (
                cx + cp * rx * ca - sp * ry * sa,
                cy + sp * rx * ca + cp * ry * sa,
            )
        })
        .collect()
}

/// Lucide `layout-grid` (TheButcherID «Обзор»).
fn draw_layout_grid(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let l = Lucide::new(center, size, color);
    for (x, y) in [(3.0, 3.0), (14.0, 3.0), (14.0, 14.0), (3.0, 14.0)] {
        l.rect(p, x, y, 7.0, 7.0, 1.0);
    }
}

/// Lucide `settings-2` (TheButcherID «Настройки»).
fn draw_settings2(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let l = Lucide::new(center, size, color);
    l.line(p, &[(14.0, 17.0), (5.0, 17.0)]);
    l.line(p, &[(19.0, 7.0), (10.0, 7.0)]);
    l.circle(p, 17.0, 17.0, 3.0);
    l.circle(p, 7.0, 7.0, 3.0);
}

/// Lucide `wallet` (TheButcherID «MiBucks»).
fn draw_wallet(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let l = Lucide::new(center, size, color);
    let mut a = vec![(19.0, 7.0)];
    line_to(&mut a, 19.0, 4.0);
    arc_to(&mut a, (18.0, 3.0), 1.0, 1.0, 0.0, false, false);
    line_to(&mut a, 5.0, 3.0);
    arc_to(&mut a, (5.0, 7.0), 2.0, 2.0, 0.0, false, false);
    line_to(&mut a, 20.0, 7.0);
    arc_to(&mut a, (21.0, 8.0), 1.0, 1.0, 0.0, false, true);
    line_to(&mut a, 21.0, 12.0);
    line_to(&mut a, 18.0, 12.0);
    arc_to(&mut a, (18.0, 16.0), 2.0, 2.0, 0.0, false, false);
    line_to(&mut a, 21.0, 16.0);
    arc_to(&mut a, (22.0, 15.0), 1.0, 1.0, 0.0, false, false);
    line_to(&mut a, 22.0, 13.0);
    arc_to(&mut a, (21.0, 12.0), 1.0, 1.0, 0.0, false, false);
    l.line(p, &a);

    let mut b = vec![(3.0, 5.0)];
    line_to(&mut b, 3.0, 19.0);
    arc_to(&mut b, (5.0, 21.0), 2.0, 2.0, 0.0, false, false);
    line_to(&mut b, 20.0, 21.0);
    arc_to(&mut b, (21.0, 20.0), 1.0, 1.0, 0.0, false, false);
    line_to(&mut b, 21.0, 16.0);
    l.line(p, &b);
}

/// Lucide `user-round` (TheButcherID «Личные данные»).
fn draw_user_round(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let l = Lucide::new(center, size, color);
    l.circle(p, 12.0, 8.0, 5.0);
    let mut body = vec![(20.0, 21.0)];
    arc_to(&mut body, (4.0, 21.0), 8.0, 8.0, 0.0, false, false);
    l.line(p, &body);
}

/// Lucide `message-circle` (TheButcherID «Чаты»).
pub fn draw_message_circle_icon(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let l = Lucide::new(center, size, color);
    let mut bubble = vec![(2.992, 16.342)];
    arc_to(&mut bubble, (3.086, 17.509), 2.0, 2.0, 0.0, false, true);
    line_to(&mut bubble, 2.021, 20.799);
    arc_to(&mut bubble, (3.257, 21.967), 1.0, 1.0, 0.0, false, false);
    line_to(&mut bubble, 6.670, 20.969);
    arc_to(&mut bubble, (7.769, 21.061), 2.0, 2.0, 0.0, false, true);
    arc_to(&mut bubble, (2.992, 16.342), 10.0, 10.0, 0.0, true, false);
    l.path(p, &bubble, true);
}

/// The TheButcherLauncher application icon — dark plum glass tile with a
/// raspberry ribbon and a white snowflake (assets/icon_256.png).
pub fn brand_tile(p: &Painter, rect: Rect, radius: f32, glow: f32, _time: f32, _holiday: bool) {
    let _ = (radius, glow);
    let mut drawn = false;
    APP_LOGO.with(|cell| {
        if let Some(tex) = cell.borrow().as_ref() {
            p.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            drawn = true;
        }
    });
    if !drawn {
        let radius = radius.clamp(0.0, rect.width() * 0.5);
        p.rect_filled(rect, cr(radius), WHITE);
        draw_icon(
            p,
            Icon::Snowflake,
            rect.center(),
            rect.width() * 0.68,
            Color32::from_rgb(15, 15, 17),
        );
    }
}

/// Rotating spinner arc.
pub fn spinner(p: &Painter, center: Pos2, radius: f32, width: f32, angle: f32, color: Color32) {
    let mut pts = Vec::with_capacity(23);
    for i in 0..=22 {
        let a = (angle + 250.0 * i as f32 / 22.0).to_radians();
        pts.push(center + vec2(a.cos() * radius, a.sin() * radius));
    }
    p.add(egui::Shape::line(pts, Stroke::new(width, color)));
}

/// Solid status dot.
pub fn status_dot(
    p: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    time: f32,
    pulse_speed: f32,
    halo: bool,
    phase: f32,
) {
    let _ = (time, pulse_speed, halo, phase);
    p.circle_filled(center, radius, color);
}
