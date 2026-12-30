//! Icon set rendered from open-source SVGs (Lucide + Simple Icons Discord) into a single atlas.

use crate::theme::*;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions, vec2};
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

/// Draw an atlas icon centred at `center`, tinted with `color`.
pub fn draw_icon(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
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
