//! Winter slate / ice / white design system with SF Pro typography.

use eframe::egui::epaint::text::LayoutJob;
pub use eframe::egui::Color32;
use eframe::egui::{
    self, Align2, FontData, FontDefinitions, FontFamily, FontId, Galley, Painter, Pos2, Rect,
    Stroke, TextStyle, Visuals,
};
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Palette — The Butcher black / red / white (+ festive gold & ice accents)
// ---------------------------------------------------------------------------

// Neutral near-black window palette (TheButcherID dark style, no blue cast).
pub const BG: Color32 = Color32::from_rgb(10, 10, 12);
pub const SURFACE: Color32 = Color32::from_rgb(18, 18, 20);
pub const SURFACE_2: Color32 = Color32::from_rgb(25, 25, 28);
pub const SURFACE_3: Color32 = Color32::from_rgb(37, 37, 41);
pub const INPUT_BG: Color32 = Color32::from_rgb(12, 12, 14);
/// Shared near-black fill of every window/card across Settings, Help, Account.
pub const CARD: Color32 = Color32::from_rgb(15, 15, 17);
/// Dark label/icon colour on solid white buttons and active pills.
pub const INK_DARK: Color32 = Color32::from_rgb(15, 15, 17);

// Accent of the selected game (MiStrike) — raspberry #BD1252.
pub const GAME_ACCENT: Color32 = Color32::from_rgb(0xBD, 0x12, 0x52);
pub const GAME_ACCENT_SOFT: Color32 = Color32::from_rgb(0xE0, 0x48, 0x84);

// Regular accent for every other section: plain white. The historical RED*
// identifiers are kept so the shared widgets stay unchanged.
pub const RED: Color32 = WHITE;
pub const RED_BRIGHT: Color32 = WHITE;
pub const RED_HOVER: Color32 = WHITE;

pub const WHITE: Color32 = Color32::from_rgb(255, 255, 255);
pub const INK: Color32 = Color32::from_rgb(245, 245, 247);
pub const INK_SOFT: Color32 = Color32::from_rgb(212, 213, 217);
pub const MUTED: Color32 = Color32::from_rgb(158, 160, 166);
pub const DIM: Color32 = Color32::from_rgb(113, 115, 122);

pub const GOLD_BRIGHT: Color32 = Color32::from_rgb(243, 220, 180);
pub const GREEN: Color32 = Color32::from_rgb(126, 216, 169);
pub const AMBER: Color32 = Color32::from_rgb(240, 194, 125);
pub const VIOLET: Color32 = Color32::from_rgb(155, 167, 255);
pub const ERROR: Color32 = Color32::from_rgb(255, 156, 156);

// ---------------------------------------------------------------------------
// Colour helpers
// ---------------------------------------------------------------------------

#[inline]
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

#[inline]
pub fn with_alpha_f(color: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    with_alpha(color, a)
}

#[inline]
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

#[inline]
pub fn cr(radius: f32) -> egui::CornerRadius {
    egui::CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8)
}

// ---------------------------------------------------------------------------
// Typography — San Francisco (SF Pro Text / Display / Rounded)
// ---------------------------------------------------------------------------

fn family(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

/// SF Pro Text Regular — body copy.
pub fn text(size: f32) -> FontId {
    FontId::new(size, family("sf_text"))
}

/// SF Pro Text Medium.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, family("sf_medium"))
}

/// SF Pro Display Semibold.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, family("sf_semibold"))
}

/// SF Pro Display Bold.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, family("sf_bold"))
}

/// SF Pro Display Heavy — main headlines.
/// SF Pro Rounded Semibold — timer numerals.
pub fn rounded(size: f32) -> FontId {
    FontId::new(size, family("sf_rounded"))
}

/// SF Pro Rounded Bold — monogram / brand.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let entries: [(&str, &[u8]); 9] = [
        ("sf_text_reg", include_bytes!("../assets/fonts/sf-text-regular.otf")),
        ("sf_text_med", include_bytes!("../assets/fonts/sf-text-medium.otf")),
        ("sf_display_reg", include_bytes!("../assets/fonts/sf-display-regular.otf")),
        ("sf_display_med", include_bytes!("../assets/fonts/sf-display-medium.otf")),
        ("sf_display_semi", include_bytes!("../assets/fonts/sf-display-semibold.otf")),
        ("sf_display_bold", include_bytes!("../assets/fonts/sf-display-bold.otf")),
        ("sf_display_heavy", include_bytes!("../assets/fonts/sf-display-heavy.otf")),
        ("sf_rounded_semi", include_bytes!("../assets/fonts/sf-rounded-semibold.otf")),
        ("sf_rounded_bold", include_bytes!("../assets/fonts/sf-rounded-bold.otf")),
    ];

    for (name, bytes) in entries {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let chain = |names: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = names.iter().map(|s| (*s).to_owned()).collect();
        v.extend(fallback.iter().cloned());
        v
    };

    fonts.families.insert(family("sf_text"), chain(&["sf_text_reg"]));
    fonts.families.insert(family("sf_medium"), chain(&["sf_text_med"]));
    fonts.families.insert(family("sf_semibold"), chain(&["sf_display_semi", "sf_display_med"]));
    fonts.families.insert(family("sf_bold"), chain(&["sf_display_bold", "sf_display_semi"]));
    fonts.families.insert(family("sf_heavy"), chain(&["sf_display_heavy", "sf_display_bold"]));
    fonts.families.insert(family("sf_rounded"), chain(&["sf_rounded_semi", "sf_display_semi"]));
    fonts.families.insert(family("sf_rounded_bold"), chain(&["sf_rounded_bold", "sf_display_bold"]));
    fonts
        .families
        .insert(FontFamily::Proportional, chain(&["sf_text_reg", "sf_display_reg"]));
    fonts.families.insert(
        FontFamily::Monospace,
        chain(&["sf_rounded", "sf_text_reg"])
            .into_iter()
            .chain(default_mono)
            .collect(),
    );

    ctx.set_fonts(fonts);
}

pub fn install_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.18;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(0);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.faint_bg_color = SURFACE;
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = with_alpha(RED, 130);
    visuals.selection.stroke = Stroke::new(1.5_f32, WHITE);
    visuals.hyperlink_color = RED_HOVER;
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, RED_HOVER);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.hovered.bg_fill = SURFACE_2;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.active.bg_fill = SURFACE_3;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.open.bg_fill = INPUT_BG;
    visuals.widgets.open.bg_stroke = Stroke::NONE;
    visuals.window_stroke = Stroke::NONE;
    style.visuals = visuals;

    style.text_styles.insert(TextStyle::Body, text(14.0));
    style.text_styles.insert(TextStyle::Button, medium(14.0));
    style.text_styles.insert(TextStyle::Small, text(12.0));
    style.text_styles.insert(TextStyle::Heading, bold(24.0));
    style.text_styles.insert(TextStyle::Monospace, rounded(13.0));

    ctx.set_style(style);
}

// ---------------------------------------------------------------------------
// Text layout & painting
// ---------------------------------------------------------------------------

pub fn layout_job(
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
    wrap_width: f32,
    line_height: Option<f32>,
) -> LayoutJob {
    let mut job = LayoutJob::simple(text.to_owned(), font, color, wrap_width);
    for section in &mut job.sections {
        section.format.extra_letter_spacing = tracking;
        section.format.line_height = line_height;
    }
    job
}

pub fn layout(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
    wrap_width: f32,
    line_height: Option<f32>,
) -> Arc<Galley> {
    painter.layout_job(layout_job(
        text,
        font,
        color,
        tracking,
        wrap_width,
        line_height,
    ))
}

pub fn text_width(painter: &Painter, text: &str, font: FontId, tracking: f32) -> f32 {
    layout(painter, text, font, INK, tracking, f32::INFINITY, None)
        .size()
        .x
}

#[allow(clippy::too_many_arguments)]
pub fn paint_text(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
    wrap_width: f32,
    line_height: Option<f32>,
) -> Rect {
    let galley = layout(painter, text, font, color, tracking, wrap_width, line_height);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

pub fn ellipsize_middle(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let full = layout(painter, text, font.clone(), INK, 0.0, f32::INFINITY, None);
    if full.size().x <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 4 {
        return text.to_owned();
    }
    let measure = |s: &str| {
        layout(painter, s, font.clone(), INK, 0.0, f32::INFINITY, None)
            .size()
            .x
    };
    let mut lo = 1usize;
    let mut hi = chars.len();
    let mut best = "…".to_owned();
    while lo <= hi {
        let keep = (lo + hi) / 2;
        let tail = keep / 2;
        let head = keep - tail;
        let mut candidate: String = chars[..head].iter().collect();
        candidate.push('…');
        candidate.extend(chars[chars.len() - tail..].iter());
        if measure(&candidate) <= max_width {
            best = candidate;
            lo = keep + 1;
        } else if keep == 1 {
            break;
        } else {
            hi = keep - 1;
        }
    }
    best
}

pub fn ellipsize_end(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let full = layout(painter, text, font.clone(), INK, 0.0, f32::INFINITY, None);
    if full.size().x <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let measure = |s: &str| {
        layout(painter, s, font.clone(), INK, 0.0, f32::INFINITY, None)
            .size()
            .x
    };
    let mut lo = 0usize;
    let mut hi = chars.len();
    let mut best = String::from("…");
    while lo <= hi {
        let keep = (lo + hi) / 2;
        let mut candidate: String = chars[..keep].iter().collect();
        candidate.push('…');
        if measure(&candidate) <= max_width {
            best = candidate;
            lo = keep + 1;
        } else if keep == 0 {
            break;
        } else {
            hi = keep - 1;
        }
    }
    best
}
