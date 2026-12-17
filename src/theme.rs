use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Style, Visuals};
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color32,
    pub canvas_alt: Color32,
    pub surface: Color32,
    pub surface_translucent: Color32,
    pub surface_elevated: Color32,
    pub surface_hover: Color32,
    pub accent_primary: Color32,
    pub accent_secondary: Color32,
    pub accent_sky: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_on_strong: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub checker_light: Color32,
    pub checker_dark: Color32,
    pub is_dark: bool,
}

impl Palette {
    /// Warm sunlit light theme
    pub const fn light() -> Self {
        Self {
            canvas_bg: Color32::from_rgb(0xFF, 0xEE, 0xD6), // #FFEED6
            canvas_alt: Color32::from_rgb(0xF8, 0xE6, 0xCA), // #F8E6CA
            surface: Color32::from_rgb(0xFF, 0xFB, 0xEB),   // #FFFBEB
            surface_translucent: Color32::from_rgba_premultiplied(245, 241, 226, 245),
            surface_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF), // #FFFFFF
            surface_hover: Color32::from_rgb(0xFF, 0xEF, 0xCF),    // #FFEFCF
            accent_primary: Color32::from_rgb(0xFC, 0xC5, 0x29),   // #FCC529
            accent_secondary: Color32::from_rgb(0xCF, 0x45, 0x00), // #CF4500
            accent_sky: Color32::from_rgb(0x9E, 0xDB, 0xFD),       // #9EDBFD
            text_primary: Color32::from_rgb(0x64, 0x3F, 0x3A),     // #643F3A
            text_secondary: Color32::from_rgb(0x6B, 0x45, 0x40),   // #6B4540
            text_muted: Color32::from_rgb(0xA5, 0x8C, 0x86),       // #A58C86
            text_on_strong: Color32::from_rgb(0xFF, 0xFF, 0xFF),   // #FFFFFF
            border: Color32::from_rgb(0xDC, 0xCF, 0xCB),           // #DCCFCB
            border_strong: Color32::from_rgb(0x64, 0x3F, 0x3A),    // #643F3A
            checker_light: Color32::from_rgb(0xFF, 0xF8, 0xEF),    // #FFF8EF
            checker_dark: Color32::from_rgb(0xF3, 0xE2, 0xC7),     // #F3E2C7
            is_dark: false,
        }
    }

    /// Cozy roasted-cocoa dark theme derived from the light palette
    pub const fn dark() -> Self {
        Self {
            canvas_bg: Color32::from_rgb(0x1C, 0x15, 0x14), // #1C1514
            canvas_alt: Color32::from_rgb(0x24, 0x1B, 0x19), // #241B19
            surface: Color32::from_rgb(0x2B, 0x20, 0x1E),   // #2B201E
            surface_translucent: Color32::from_rgba_premultiplied(41, 30, 28, 242),
            surface_elevated: Color32::from_rgb(0x36, 0x28, 0x25), // #362825
            surface_hover: Color32::from_rgb(0x43, 0x32, 0x2E),    // #43322E
            accent_primary: Color32::from_rgb(0xFC, 0xC5, 0x29),   // #FCC529
            accent_secondary: Color32::from_rgb(0xF0, 0x6A, 0x24), // #F06A24
            accent_sky: Color32::from_rgb(0x6E, 0xB8, 0xE6),       // #6EB8E6
            text_primary: Color32::from_rgb(0xFF, 0xF3, 0xE2),     // #FFF3E2
            text_secondary: Color32::from_rgb(0xDC, 0xCF, 0xCB),   // #DCCFCB
            text_muted: Color32::from_rgb(0xA5, 0x8C, 0x86),       // #A58C86
            text_on_strong: Color32::from_rgb(0x1C, 0x15, 0x14),   // #1C1514
            border: Color32::from_rgb(0x4A, 0x37, 0x33),           // #4A3733
            border_strong: Color32::from_rgb(0xFC, 0xC5, 0x29),    // #FCC529
            checker_light: Color32::from_rgb(0x2A, 0x20, 0x1E),    // #2A201E
            checker_dark: Color32::from_rgb(0x22, 0x19, 0x18),     // #221918
            is_dark: true,
        }
    }

    pub const fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    let p = Palette::for_mode(dark_mode);
    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = p.canvas_bg;
    visuals.window_fill = p.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::same(2);
    visuals.faint_bg_color = p.canvas_alt;
    visuals.extreme_bg_color = p.surface_elevated;
    visuals.override_text_color = Some(p.text_primary);
    visuals.selection.bg_fill =
        p.accent_primary
            .gamma_multiply(if dark_mode { 0.35 } else { 0.45 });
    visuals.selection.stroke = Stroke::new(1.5_f32, p.border_strong);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(2);

    visuals.widgets.inactive.bg_fill = p.surface_elevated;
    visuals.widgets.inactive.weak_bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.2_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(2);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(2);

    visuals.widgets.active.bg_fill = p.border_strong;
    visuals.widgets.active.weak_bg_fill = p.border_strong;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.2_f32, p.text_on_strong);
    visuals.widgets.active.corner_radius = CornerRadius::same(2);

    let mut style: Style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(4.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(8);
    ctx.set_global_style(style);
}

/// Load lightweight native Windows UI + monospace fonts directly (no bundled egui default_fonts).
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();

    let ui_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];

    for path_str in ui_candidates {
        let path = Path::new(path_str);
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_ui".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("win_ui".to_owned());
            break;
        }
    }

    let mono_candidates = [
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\lucon.ttf",
    ];
    for path_str in mono_candidates {
        let path = Path::new(path_str);
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_mono".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("win_mono".to_owned());
            break;
        }
    }

    if fonts
        .families
        .get(&FontFamily::Monospace)
        .map(|f| f.is_empty())
        .unwrap_or(true)
    {
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("win_ui".to_owned());
    }

    ctx.set_fonts(fonts);
}

/// Generates a crisp 32x32 native Windows taskbar/titlebar cat icon (no external asset files).
pub fn build_cat_window_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];

    let set_px = |buf: &mut [u8], x: i32, y: i32, col: [u8; 4]| {
        if x >= 0 && x < size as i32 && y >= 0 && y < size as i32 {
            let i = ((y as usize) * size + (x as usize)) * 4;
            buf[i..i + 4].copy_from_slice(&col);
        }
    };

    let honey = [0xFC, 0xC5, 0x29, 0xFF];
    let cocoa = [0x64, 0x3F, 0x3A, 0xFF];
    let cream = [0xFF, 0xFB, 0xEB, 0xFF];
    let persimmon = [0xCF, 0x45, 0x00, 0xFF];

    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            // Honey rounded badge background
            let dx = fx - 16.0;
            let dy = fy - 16.0;
            if dx * dx + dy * dy <= 15.2 * 15.2 {
                set_px(&mut rgba, x, y, honey);
            }

            // Cat head silhouette (cocoa)
            let hdx = (fx - 16.0) / 10.2;
            let hdy = (fy - 18.0) / 8.5;
            let in_head = hdx * hdx + hdy * hdy <= 1.0;

            // Left & right pointed ears
            let in_ear_y = (6.5..=15.5).contains(&fy);
            let in_left_ear =
                in_ear_y && fx >= 7.0 + (fy - 6.5) * 0.08 && fx <= 7.0 + (fy - 6.5) * 0.92;
            let in_right_ear =
                in_ear_y && fx <= 25.0 - (fy - 6.5) * 0.08 && fx >= 25.0 - (fy - 6.5) * 0.92;

            if in_head || in_left_ear || in_right_ear {
                set_px(&mut rgba, x, y, cocoa);
            }

            // Cream eyes
            let e1 = (fx - 12.2).hypot(fy - 17.8);
            let e2 = (fx - 19.8).hypot(fy - 17.8);
            if e1 <= 1.8 || e2 <= 1.8 {
                set_px(&mut rgba, x, y, cream);
            }

            // Tiny persimmon nose
            if (fx - 16.0).hypot(fy - 20.6) <= 1.3 {
                set_px(&mut rgba, x, y, persimmon);
            }
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
