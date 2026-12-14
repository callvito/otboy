use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, IconData, Stroke, TextStyle, Vec2,
};
use std::sync::Arc;

pub const WINDOW_W: f32 = 440.0;
pub const WINDOW_H: f32 = 560.0;

// Night palette: ink-violet surfaces, warm paper text, one lamp-amber accent.
pub const BG_TOP: Color32 = Color32::from_rgb(0x15, 0x12, 0x1D);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(0x1D, 0x17, 0x27);
pub const SURFACE: Color32 = Color32::from_rgb(0x25, 0x1F, 0x31);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x2E, 0x27, 0x3C);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(0x34, 0x2B, 0x44);
pub const TAB_SELECTED: Color32 = Color32::from_rgb(0x3B, 0x31, 0x4D);
pub const TAB_SELECTED_HOVER: Color32 = Color32::from_rgb(0x43, 0x37, 0x57);
pub const BORDER: Color32 = Color32::from_rgb(0x3A, 0x31, 0x49);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x5B, 0x4C, 0x6D);
pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xED, 0xE4);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xCB, 0xC1, 0xD5);
pub const MUTED: Color32 = Color32::from_rgb(0x9E, 0x93, 0xAB);
pub const FAINT: Color32 = Color32::from_rgb(0x8A, 0x80, 0x98);
pub const ACCENT: Color32 = Color32::from_rgb(0xF1, 0xB7, 0x82);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xF8, 0xC6, 0x96);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xDC, 0xA1, 0x6E);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1C, 0x15, 0x24);
pub const CORAL: Color32 = Color32::from_rgb(0xEE, 0xA8, 0x9A);
pub const CORAL_HOVER: Color32 = Color32::from_rgb(0xF6, 0xBC, 0xAF);
pub const ACCENT_TINT: Color32 = Color32::from_rgb(0x32, 0x29, 0x3C);

const SEMIBOLD: &str = "semibold";

pub fn font_sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);

    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "fira_sans".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/FiraSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "fira_sans_semibold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/FiraSans-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "fira_mono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/FiraMono-Medium.ttf"
        ))),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["fira_sans".to_owned(), "fira_sans_semibold".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["fira_mono".to_owned(), "fira_sans".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        vec!["fira_sans_semibold".to_owned(), "fira_sans".to_owned()],
    );
    ctx.set_fonts(fonts);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size = Vec2::new(40.0, 36.0);

        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = None;
        style.visuals.panel_fill = BG_BOTTOM;
        style.visuals.window_fill = SURFACE;
        style.visuals.extreme_bg_color = SURFACE;
        style.visuals.selection.bg_fill = Color32::from_rgb(0x5C, 0x45, 0x5E);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);

        style
            .text_styles
            .insert(TextStyle::Body, font_sans(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, font_sans(14.0));
        style
            .text_styles
            .insert(TextStyle::Small, font_sans(12.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, font_mono(14.0));
        style
            .text_styles
            .insert(TextStyle::Heading, font_semibold(24.0));
    });
}

/// Draws the window icon at runtime: a warm crescent on an ink-violet tile.
pub fn app_icon() -> IconData {
    const SIZE: u32 = 64;
    const SAMPLES: u32 = 4;
    const TILE: [u8; 3] = [0x22, 0x1B, 0x2E];
    const MOON: [u8; 3] = [0xF1, 0xB7, 0x82];

    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut tile_hits = 0u32;
            let mut moon_hits = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    if rounded_rect_distance(px, py, 32.0, 32.0, 30.0, 15.0) <= 0.0 {
                        tile_hits += 1;
                    }
                    let in_moon = (px - 27.0).hypot(py - 35.0) <= 17.5;
                    let in_bite = (px - 37.0).hypot(py - 25.0) <= 23.5;
                    if in_moon && !in_bite {
                        moon_hits += 1;
                    }
                }
            }
            let total = (SAMPLES * SAMPLES) as f32;
            let tile = tile_hits as f32 / total;
            let moon = moon_hits as f32 / total;

            let mut channels = [0u8; 3];
            for (c, out) in channels.iter_mut().enumerate() {
                let mixed = TILE[c] as f32 * (1.0 - moon) + MOON[c] as f32 * moon;
                *out = mixed.round() as u8;
            }
            rgba.extend_from_slice(&[
                channels[0],
                channels[1],
                channels[2],
                (tile * 255.0).round() as u8,
            ]);
        }
    }

    IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn rounded_rect_distance(px: f32, py: f32, cx: f32, cy: f32, half: f32, radius: f32) -> f32 {
    let qx = (px - cx).abs() - (half - radius);
    let qy = (py - cy).abs() - (half - radius);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - radius
}
