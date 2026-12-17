use crate::viewport::Rotation;
use image::imageops::{self, FilterType};
use image::{ImageFormat, Rgba, RgbaImage};
use std::path::{Path, PathBuf};

pub const PREVIEW_MAX_EDGE: u32 = 1280;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Crop,
    Enhance,
    Stylize,
    Markup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectPreset {
    // Standard (15)
    Freeform,
    Original,
    Square,
    R9x16,
    R16x9,
    R4x5,
    R5x4,
    R3x4,
    R4x3,
    R2x3,
    R3x2,
    R5x7,
    R7x5,
    R1x2,
    R2x1,
    // Social Media (7)
    InstagramStory,
    InstagramPost,
    FacebookPost,
    XCover,
    YouTube,
    LinkedInCover,
    LinkedInPost,
}

impl AspectPreset {
    pub const STANDARD: &'static [AspectPreset] = &[
        Self::Freeform,
        Self::Original,
        Self::Square,
        Self::R9x16,
        Self::R16x9,
        Self::R4x5,
        Self::R5x4,
        Self::R3x4,
        Self::R4x3,
        Self::R2x3,
        Self::R3x2,
        Self::R5x7,
        Self::R7x5,
        Self::R1x2,
        Self::R2x1,
    ];

    pub const SOCIAL: &'static [AspectPreset] = &[
        Self::InstagramStory,
        Self::InstagramPost,
        Self::FacebookPost,
        Self::XCover,
        Self::YouTube,
        Self::LinkedInCover,
        Self::LinkedInPost,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Freeform => "Freeform",
            Self::Original => "Original",
            Self::Square => "1:1",
            Self::R9x16 => "9:16",
            Self::R16x9 => "16:9",
            Self::R4x5 => "4:5",
            Self::R5x4 => "5:4",
            Self::R3x4 => "3:4",
            Self::R4x3 => "4:3",
            Self::R2x3 => "2:3",
            Self::R3x2 => "3:2",
            Self::R5x7 => "5:7",
            Self::R7x5 => "7:5",
            Self::R1x2 => "1:2",
            Self::R2x1 => "2:1",
            Self::InstagramStory => "IG Story",
            Self::InstagramPost => "IG Post",
            Self::FacebookPost => "FB Post",
            Self::XCover => "X Cover",
            Self::YouTube => "YouTube",
            Self::LinkedInCover => "LI Cover",
            Self::LinkedInPost => "LI Post",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Freeform => "Freeform crop",
            Self::Original => "Original aspect ratio",
            Self::Square => "Square (1:1)",
            Self::R9x16 => "9:16",
            Self::R16x9 => "16:9",
            Self::R4x5 => "4:5",
            Self::R5x4 => "5:4",
            Self::R3x4 => "3:4",
            Self::R4x3 => "4:3",
            Self::R2x3 => "2:3",
            Self::R3x2 => "3:2",
            Self::R5x7 => "5:7",
            Self::R7x5 => "7:5",
            Self::R1x2 => "1:2",
            Self::R2x1 => "2:1",
            Self::InstagramStory => "Instagram story (9:16)",
            Self::InstagramPost => "Instagram post (4:5)",
            Self::FacebookPost => "Facebook post (1.91:1)",
            Self::XCover => "X cover (3:1)",
            Self::YouTube => "YouTube (16:9)",
            Self::LinkedInCover => "LinkedIn cover (4:1)",
            Self::LinkedInPost => "LinkedIn post (1.91:1)",
        }
    }

    /// Returns target width / height ratio, or `None` for Freeform.
    pub fn ratio(self, img_w: u32, img_h: u32) -> Option<f32> {
        match self {
            Self::Freeform => None,
            Self::Original => Some(img_w.max(1) as f32 / img_h.max(1) as f32),
            Self::Square => Some(1.0),
            Self::R9x16 | Self::InstagramStory => Some(9.0 / 16.0),
            Self::R16x9 | Self::YouTube => Some(16.0 / 9.0),
            Self::R4x5 | Self::InstagramPost => Some(4.0 / 5.0),
            Self::R5x4 => Some(5.0 / 4.0),
            Self::R3x4 => Some(3.0 / 4.0),
            Self::R4x3 => Some(4.0 / 3.0),
            Self::R2x3 => Some(2.0 / 3.0),
            Self::R3x2 => Some(3.0 / 2.0),
            Self::R5x7 => Some(5.0 / 7.0),
            Self::R7x5 => Some(7.0 / 5.0),
            Self::R1x2 => Some(1.0 / 2.0),
            Self::R2x1 => Some(2.0),
            Self::FacebookPost | Self::LinkedInPost => Some(1.91),
            Self::XCover => Some(3.0),
            Self::LinkedInCover => Some(4.0),
        }
    }
}

/// Normalized crop rectangle in `[0.0, 1.0]` relative to the oriented+straightened image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for CropRect {
    fn default() -> Self {
        Self::full()
    }
}

impl CropRect {
    pub const fn full() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }

    pub fn is_full(&self) -> bool {
        self.x <= 0.001 && self.y <= 0.001 && self.w >= 0.999 && self.h >= 0.999
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn clamped(mut self) -> Self {
        const MIN_DIM: f32 = 0.04;
        self.w = self.w.clamp(MIN_DIM, 1.0);
        self.h = self.h.clamp(MIN_DIM, 1.0);
        self.x = self.x.clamp(0.0, 1.0 - self.w);
        self.y = self.y.clamp(0.0, 1.0 - self.h);
        self
    }

    /// Computes the largest centered crop rectangle matching `target_ratio = w_px / h_px`
    /// inside an image of pixel dimensions `(img_w, img_h)`.
    pub fn fit_aspect(target_ratio: f32, img_w: u32, img_h: u32) -> Self {
        let iw = img_w.max(1) as f32;
        let ih = img_h.max(1) as f32;
        let img_ratio = iw / ih;
        if target_ratio <= 0.0 {
            return Self::full();
        }
        if target_ratio >= img_ratio {
            let h = (img_ratio / target_ratio).clamp(0.04, 1.0);
            Self {
                x: 0.0,
                y: (1.0 - h) * 0.5,
                w: 1.0,
                h,
            }
        } else {
            let w = (target_ratio / img_ratio).clamp(0.04, 1.0);
            Self {
                x: (1.0 - w) * 0.5,
                y: 0.0,
                w,
                h: 1.0,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterPreset {
    Original,
    Sunlit,
    Creamy,
    BlackAndWhite,
    Noir,
    Sepia,
    Vivid,
    CoolSky,
    Vintage,
}

impl FilterPreset {
    pub const ALL: &'static [FilterPreset] = &[
        Self::Original,
        Self::Sunlit,
        Self::Creamy,
        Self::BlackAndWhite,
        Self::Noir,
        Self::Sepia,
        Self::Vivid,
        Self::CoolSky,
        Self::Vintage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Sunlit => "Sunlit",
            Self::Creamy => "Creamy",
            Self::BlackAndWhite => "B&W",
            Self::Noir => "Noir",
            Self::Sepia => "Sepia",
            Self::Vivid => "Vivid",
            Self::CoolSky => "Cool Sky",
            Self::Vintage => "Vintage",
        }
    }

    /// Representative swatch RGB for the preset card.
    pub fn swatch_rgb(self) -> [u8; 3] {
        match self {
            Self::Original => [0xDC, 0xCF, 0xCB],
            Self::Sunlit => [0xFC, 0xC5, 0x29],
            Self::Creamy => [0xFF, 0xEE, 0xD6],
            Self::BlackAndWhite => [0x88, 0x88, 0x88],
            Self::Noir => [0x2B, 0x26, 0x25],
            Self::Sepia => [0xA6, 0x7B, 0x5B],
            Self::Vivid => [0xCF, 0x45, 0x00],
            Self::CoolSky => [0x9E, 0xDB, 0xFD],
            Self::Vintage => [0xC9, 0x9E, 0x7A],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjustments {
    pub brightness: f32, // -100..100
    pub exposure: f32,   // -100..100
    pub contrast: f32,   // -100..100
    pub highlights: f32, // -100..100
    pub shadows: f32,    // -100..100
    pub saturation: f32, // -100..100
    pub warmth: f32,     // -100..100
    pub vignette: f32,   // 0..100
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            saturation: 0.0,
            warmth: 0.0,
            vignette: 0.0,
        }
    }
}

impl Adjustments {
    pub fn is_identity(&self) -> bool {
        self.brightness.abs() < 0.01
            && self.exposure.abs() < 0.01
            && self.contrast.abs() < 0.01
            && self.highlights.abs() < 0.01
            && self.shadows.abs() < 0.01
            && self.saturation.abs() < 0.01
            && self.warmth.abs() < 0.01
            && self.vignette.abs() < 0.01
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkupTool {
    Pen,
    Highlighter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkupStroke {
    pub tool: MarkupTool,
    pub color: [u8; 3],
    /// Radius as a fraction of the image's shortest edge (resolution-independent!).
    pub radius_norm: f32,
    /// Normalized `(x, y)` points in `[0.0, 1.0]` relative to the oriented+straightened image.
    pub points: Vec<[f32; 2]>,
}

pub const MARKUP_SWATCHES: &[(&str, [u8; 3])] = &[
    ("Cocoa", [0x64, 0x3F, 0x3A]),
    ("Honey", [0xFC, 0xC5, 0x29]),
    ("Persimmon", [0xCF, 0x45, 0x00]),
    ("Sky", [0x9E, 0xDB, 0xFD]),
    ("White", [0xFF, 0xFF, 0xFF]),
    ("Black", [0x1C, 0x15, 0x14]),
];

#[derive(Debug, Clone, PartialEq)]
pub struct EditParams {
    pub rotation: Rotation,
    pub flip_h: bool,
    pub flip_v: bool,
    pub straighten_deg: f32, // -45.0..=45.0
    pub aspect_preset: AspectPreset,
    pub crop: CropRect,
    pub adjustments: Adjustments,
    pub filter: FilterPreset,
    pub filter_intensity: f32, // 0.0..=1.0
    pub strokes: Vec<MarkupStroke>,
}

impl Default for EditParams {
    fn default() -> Self {
        Self {
            rotation: Rotation::Deg0,
            flip_h: false,
            flip_v: false,
            straighten_deg: 0.0,
            aspect_preset: AspectPreset::Freeform,
            crop: CropRect::full(),
            adjustments: Adjustments::default(),
            filter: FilterPreset::Original,
            filter_intensity: 1.0,
            strokes: Vec::new(),
        }
    }
}

impl EditParams {
    pub fn is_modified(&self) -> bool {
        self.rotation != Rotation::Deg0
            || self.flip_h
            || self.flip_v
            || self.straighten_deg.abs() > 0.01
            || !self.crop.is_full()
            || !self.adjustments.is_identity()
            || (self.filter != FilterPreset::Original && self.filter_intensity > 0.001)
            || !self.strokes.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct EditHistory {
    undo_stack: Vec<EditParams>,
    redo_stack: Vec<EditParams>,
}

impl EditHistory {
    const MAX_ENTRIES: usize = 64;

    pub fn push(&mut self, snapshot: EditParams) {
        if self.undo_stack.last() == Some(&snapshot) {
            return;
        }
        if self.undo_stack.len() >= Self::MAX_ENTRIES {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: &mut EditParams) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(current.clone());
            *current = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, current: &mut EditParams) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(current.clone());
            *current = next;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

/// Converts an `egui::ColorImage` to `RgbaImage`.
pub fn color_image_to_rgba(img: &egui::ColorImage) -> RgbaImage {
    let w = img.width() as u32;
    let h = img.height() as u32;
    let mut raw = Vec::with_capacity((w * h * 4) as usize);
    for c in &img.pixels {
        raw.extend_from_slice(&c.to_srgba_unmultiplied());
    }
    RgbaImage::from_raw(w, h, raw).unwrap_or_else(|| RgbaImage::new(1, 1))
}

/// Converts an `RgbaImage` to `egui::ColorImage`.
pub fn rgba_to_color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

/// Downscales an image to `<= max_edge` on its longest side for responsive 60fps preview rendering.
pub fn make_working_buffer(src: &RgbaImage, max_edge: u32) -> RgbaImage {
    let (w, h) = src.dimensions();
    let longest = w.max(h);
    if longest <= max_edge || longest == 0 {
        return src.clone();
    }
    let scale = max_edge as f32 / longest as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    imageops::resize(src, nw, nh, FilterType::Triangle)
}

/// Computes the minimum uniform zoom factor needed when rotating a `(w, h)` rectangle by `angle_rad`
/// so that the output rectangle stays 100% inside the rotated source image (zero black corners).
pub fn straighten_auto_zoom(w: f32, h: f32, angle_rad: f32) -> f32 {
    let a = angle_rad.abs();
    if a < 1e-5 || w <= 0.0 || h <= 0.0 {
        return 1.0;
    }
    let (sin_a, cos_a) = a.sin_cos();
    let scale_x = cos_a + sin_a * (h / w);
    let scale_y = cos_a + sin_a * (w / h);
    scale_x.max(scale_y).max(1.0)
}

/// Applies 90° rotation, H/V flip, and straighten (with automatic zoom-to-fill).
pub fn apply_geometry_pre_crop(src: &RgbaImage, params: &EditParams) -> RgbaImage {
    let mut img = match params.rotation {
        Rotation::Deg0 => src.clone(),
        Rotation::Deg90 => imageops::rotate90(src),
        Rotation::Deg180 => imageops::rotate180(src),
        Rotation::Deg270 => imageops::rotate270(src),
    };
    if params.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if params.flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }
    if params.straighten_deg.abs() > 0.01 {
        img = straighten_image(&img, params.straighten_deg);
    }
    img
}

/// Bilinear rotation by `deg` with automatic zoom-to-fill so no empty/black corners appear.
pub fn straighten_image(src: &RgbaImage, deg: f32) -> RgbaImage {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 || deg.abs() < 0.01 {
        return src.clone();
    }
    let rad = deg.to_radians();
    let zoom = straighten_auto_zoom(w as f32, h as f32, rad);
    let inv_zoom = 1.0 / zoom;
    let (sin_a, cos_a) = (-rad).sin_cos();
    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;

    let mut out = RgbaImage::new(w, h);
    let src_raw = src.as_raw();
    let out_raw = out.as_mut();
    let w_usize = w as usize;
    let max_x = (w - 1) as f32;
    let max_y = (h - 1) as f32;

    for y in 0..h {
        let dy = (y as f32 - cy) * inv_zoom;
        for x in 0..w {
            let dx = (x as f32 - cx) * inv_zoom;
            let sx = (cx + dx * cos_a - dy * sin_a).clamp(0.0, max_x);
            let sy = (cy + dx * sin_a + dy * cos_a).clamp(0.0, max_y);

            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(w_usize - 1);
            let y1 = (y0 + 1).min((h - 1) as usize);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;

            let i00 = (y0 * w_usize + x0) * 4;
            let i10 = (y0 * w_usize + x1) * 4;
            let i01 = (y1 * w_usize + x0) * 4;
            let i11 = (y1 * w_usize + x1) * 4;

            let oi = ((y as usize) * w_usize + (x as usize)) * 4;
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;

            for c in 0..4 {
                let v = src_raw[i00 + c] as f32 * w00
                    + src_raw[i10 + c] as f32 * w10
                    + src_raw[i01 + c] as f32 * w01
                    + src_raw[i11 + c] as f32 * w11;
                out_raw[oi + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Applies color/tone adjustments + stylize filter in-place in a single fast pass.
pub fn apply_color_and_filter_in_place(
    img: &mut RgbaImage,
    adj: &Adjustments,
    filter: FilterPreset,
    filter_intensity: f32,
) {
    let has_adj = !adj.is_identity();
    let intensity = filter_intensity.clamp(0.0, 1.0);
    let has_filter = filter != FilterPreset::Original && intensity > 0.001;
    if !has_adj && !has_filter {
        return;
    }

    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }

    let brightness = adj.brightness / 100.0 * 0.35;
    let exposure = 2.0_f32.powf(adj.exposure / 100.0 * 1.5);
    let contrast = 1.0 + adj.contrast / 100.0;
    let highlights = adj.highlights / 100.0 * 0.45;
    let shadows = adj.shadows / 100.0 * 0.45;
    let sat = 1.0 + adj.saturation / 100.0;
    let warmth = adj.warmth / 100.0 * 0.16;
    let vignette = adj.vignette / 100.0;

    let inv_cx = 2.0 / w as f32;
    let inv_cy = 2.0 / h as f32;
    let raw = img.as_mut();

    for y in 0..h {
        let ny = (y as f32 + 0.5) * inv_cy - 1.0;
        let ny2 = ny * ny;
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let mut r = raw[idx] as f32 / 255.0;
            let mut g = raw[idx + 1] as f32 / 255.0;
            let mut b = raw[idx + 2] as f32 / 255.0;

            if has_adj {
                // Exposure + Brightness
                r = r * exposure + brightness;
                g = g * exposure + brightness;
                b = b * exposure + brightness;

                // Contrast around 0.5
                r = (r - 0.5) * contrast + 0.5;
                g = (g - 0.5) * contrast + 0.5;
                b = (b - 0.5) * contrast + 0.5;

                // Highlights & Shadows
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let hi_mask = ((lum - 0.5) * 2.0).clamp(0.0, 1.0);
                let sh_mask = ((0.5 - lum) * 2.0).clamp(0.0, 1.0);
                let tone_delta = highlights * hi_mask * hi_mask + shadows * sh_mask * sh_mask;
                r += tone_delta;
                g += tone_delta;
                b += tone_delta;

                // Warmth
                r += warmth;
                g += warmth * 0.18;
                b -= warmth;

                // Saturation
                let lum2 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                r = lum2 + (r - lum2) * sat;
                g = lum2 + (g - lum2) * sat;
                b = lum2 + (b - lum2) * sat;

                // Vignette
                if vignette > 0.001 {
                    let nx = (x as f32 + 0.5) * inv_cx - 1.0;
                    let dist2 = (nx * nx + ny2) * 0.5;
                    let vig = (1.0 - vignette * dist2 * 0.85).clamp(0.15, 1.0);
                    r *= vig;
                    g *= vig;
                    b *= vig;
                }
            }

            r = r.clamp(0.0, 1.0);
            g = g.clamp(0.0, 1.0);
            b = b.clamp(0.0, 1.0);

            if has_filter {
                let (fr, fg, fb) = apply_filter_rgb(r, g, b, filter);
                r = r + (fr - r) * intensity;
                g = g + (fg - g) * intensity;
                b = b + (fb - b) * intensity;
            }

            raw[idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            raw[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            raw[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

pub fn apply_filter_rgb(r: f32, g: f32, b: f32, filter: FilterPreset) -> (f32, f32, f32) {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    match filter {
        FilterPreset::Original => (r, g, b),
        FilterPreset::Sunlit => {
            // Warm sunlit golden afternoon glow
            let nr = (r * 1.08 + 0.045).min(1.0);
            let ng = (g * 1.03 + 0.025).min(1.0);
            let nb = (b * 0.90 + 0.015).min(1.0);
            (nr, ng, nb)
        }
        FilterPreset::Creamy => {
            // Soft lifted shadows & warm milk tint
            let nr = 0.07 + r * 0.90 + 0.03;
            let ng = 0.06 + g * 0.89 + 0.02;
            let nb = 0.04 + b * 0.86;
            (nr.min(1.0), ng.min(1.0), nb.min(1.0))
        }
        FilterPreset::BlackAndWhite => (lum, lum, lum),
        FilterPreset::Noir => {
            let c = ((lum - 0.5) * 1.48 + 0.46).clamp(0.0, 1.0);
            (c, c, c)
        }
        FilterPreset::Sepia => {
            let nr = (0.393 * r + 0.769 * g + 0.189 * b).min(1.0);
            let ng = (0.349 * r + 0.686 * g + 0.168 * b).min(1.0);
            let nb = (0.272 * r + 0.534 * g + 0.131 * b).min(1.0);
            (nr, ng, nb)
        }
        FilterPreset::Vivid => {
            let nr = ((lum + (r - lum) * 1.38) - 0.5) * 1.12 + 0.5;
            let ng = ((lum + (g - lum) * 1.38) - 0.5) * 1.12 + 0.5;
            let nb = ((lum + (b - lum) * 1.38) - 0.5) * 1.12 + 0.5;
            (nr.clamp(0.0, 1.0), ng.clamp(0.0, 1.0), nb.clamp(0.0, 1.0))
        }
        FilterPreset::CoolSky => {
            let nr = (r * 0.92).clamp(0.0, 1.0);
            let ng = (g * 1.01 + 0.01).clamp(0.0, 1.0);
            let nb = (b * 1.12 + 0.04).clamp(0.0, 1.0);
            (nr, ng, nb)
        }
        FilterPreset::Vintage => {
            let sr = 0.393 * r + 0.769 * g + 0.189 * b;
            let sg = 0.349 * r + 0.686 * g + 0.168 * b;
            let sb = 0.272 * r + 0.534 * g + 0.131 * b;
            let nr = (r * 0.55 + sr * 0.45) * 0.92 + 0.06;
            let ng = (g * 0.55 + sg * 0.45) * 0.90 + 0.04;
            let nb = (b * 0.55 + sb * 0.45) * 0.85 + 0.05;
            (nr.clamp(0.0, 1.0), ng.clamp(0.0, 1.0), nb.clamp(0.0, 1.0))
        }
    }
}

/// Computes automatic luminance, contrast, and saturation balancing from the image histogram.
pub fn compute_auto_enhance(src: &RgbaImage) -> Adjustments {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return Adjustments::default();
    }
    let step = ((w * h) / 16_384).max(1) as usize;
    let raw = src.as_raw();
    let total_px = (w * h) as usize;

    let mut hist = [0u32; 256];
    let mut sum_lum = 0.0_f64;
    let mut sum_sat = 0.0_f64;
    let mut count = 0u64;

    let mut i = 0usize;
    while i < total_px {
        let base = i * 4;
        let r = raw[base] as f64 / 255.0;
        let g = raw[base + 1] as f64 / 255.0;
        let b = raw[base + 2] as f64 / 255.0;
        let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 1e-4 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        hist[(lum * 255.0).round() as usize] += 1;
        sum_lum += lum;
        sum_sat += sat;
        count += 1;
        i += step;
    }

    if count == 0 {
        return Adjustments::default();
    }

    let mean_lum = (sum_lum / count as f64) as f32;
    let mean_sat = (sum_sat / count as f64) as f32;

    // 5th and 95th percentile luminance
    let lo_target = (count as f64 * 0.05) as u32;
    let hi_target = (count as f64 * 0.95) as u32;
    let mut acc = 0u32;
    let mut p05 = 0.0_f32;
    let mut p95 = 1.0_f32;
    for (bin, &c) in hist.iter().enumerate() {
        let prev = acc;
        acc += c;
        if prev < lo_target && acc >= lo_target {
            p05 = bin as f32 / 255.0;
        }
        if prev < hi_target && acc >= hi_target {
            p95 = bin as f32 / 255.0;
        }
    }

    let range = (p95 - p05).max(0.05);
    let brightness = ((0.50 - mean_lum) * 85.0).clamp(-35.0, 35.0).round();
    let contrast = (((0.78 - range) * 60.0).clamp(-15.0, 35.0)).round();
    let shadows = if p05 < 0.12 && mean_lum < 0.45 {
        18.0
    } else {
        0.0
    };
    let highlights = if p95 > 0.94 && mean_lum > 0.58 {
        -16.0
    } else {
        0.0
    };
    let saturation = ((0.38 - mean_sat) * 45.0).clamp(0.0, 22.0).round();

    Adjustments {
        brightness,
        exposure: 0.0,
        contrast,
        highlights,
        shadows,
        saturation,
        warmth: 0.0,
        vignette: 0.0,
    }
}

/// Rasterizes freehand pen and translucent highlighter strokes directly onto `img`.
pub fn rasterize_markup_in_place(img: &mut RgbaImage, strokes: &[MarkupStroke]) {
    if strokes.is_empty() {
        return;
    }
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let min_dim = w.min(h) as f32;

    for stroke in strokes {
        if stroke.points.is_empty() {
            continue;
        }
        let radius = (stroke.radius_norm * min_dim).max(1.0);
        let alpha = match stroke.tool {
            MarkupTool::Pen => 1.0_f32,
            MarkupTool::Highlighter => 0.38_f32,
        };

        // For highlighter, track a per-stroke coverage mask so overlapping segments in the
        // same stroke don't double-darken into blotches.
        let mut mask = if stroke.tool == MarkupTool::Highlighter {
            vec![0u8; (w * h) as usize]
        } else {
            Vec::new()
        };

        let mut draw_disc = |cx: f32, cy: f32| {
            let x0 = (cx - radius).floor().max(0.0) as u32;
            let y0 = (cy - radius).floor().max(0.0) as u32;
            let x1 = (cx + radius).ceil().min((w - 1) as f32) as u32;
            let y1 = (cy + radius).ceil().min((h - 1) as f32) as u32;
            let r2 = radius * radius;

            for py in y0..=y1 {
                let dy = py as f32 - cy;
                let dy2 = dy * dy;
                for px in x0..=x1 {
                    let dx = px as f32 - cx;
                    let d2 = dx * dx + dy2;
                    if d2 <= r2 {
                        if !mask.is_empty() {
                            mask[(py * w + px) as usize] = 1;
                        } else {
                            // Soft 1px edge antialiasing for crisp pen strokes
                            let dist = d2.sqrt();
                            let edge = (radius - dist).clamp(0.0, 1.0) * alpha;
                            blend_pixel(img, px, py, stroke.color, edge);
                        }
                    }
                }
            }
        };

        if stroke.points.len() == 1 {
            let p = stroke.points[0];
            draw_disc(p[0] * w as f32, p[1] * h as f32);
        } else {
            for seg in stroke.points.windows(2) {
                let x0 = seg[0][0] * w as f32;
                let y0 = seg[0][1] * h as f32;
                let x1 = seg[1][0] * w as f32;
                let y1 = seg[1][1] * h as f32;
                let dist = (x1 - x0).hypot(y1 - y0);
                let step = (radius * 0.35).max(1.0);
                let steps = (dist / step).ceil().max(1.0) as u32;
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    draw_disc(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
                }
            }
        }

        if !mask.is_empty() {
            for py in 0..h {
                for px in 0..w {
                    if mask[(py * w + px) as usize] != 0 {
                        blend_pixel(img, px, py, stroke.color, alpha);
                    }
                }
            }
        }
    }
}

#[inline]
fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, color: [u8; 3], alpha: f32) {
    let p = img.get_pixel_mut(x, y);
    let inv = 1.0 - alpha;
    p.0[0] = (color[0] as f32 * alpha + p.0[0] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    p.0[1] = (color[1] as f32 * alpha + p.0[1] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    p.0[2] = (color[2] as f32 * alpha + p.0[2] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    p.0[3] = p.0[3].max((alpha * 255.0).round() as u8);
}

/// Crops `img` using a normalized `CropRect`.
pub fn apply_crop(img: &RgbaImage, crop: CropRect) -> RgbaImage {
    if crop.is_full() {
        return img.clone();
    }
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img.clone();
    }
    let c = crop.clamped();
    let x = (c.x * w as f32).round().clamp(0.0, (w - 1) as f32) as u32;
    let y = (c.y * h as f32).round().clamp(0.0, (h - 1) as f32) as u32;
    let cw = ((c.w * w as f32).round() as u32).clamp(1, w - x);
    let ch = ((c.h * h as f32).round() as u32).clamp(1, h - y);
    imageops::crop_imm(img, x, y, cw, ch).to_image()
}

/// Renders the live preview image (when `apply_crop_stage` is false, keeps the full frame so
/// the interactive crop overlay can be dragged smoothly over it; when true, applies the crop).
pub fn render_edit_pipeline(
    src: &RgbaImage,
    params: &EditParams,
    apply_crop_stage: bool,
) -> RgbaImage {
    let mut img = apply_geometry_pre_crop(src, params);
    apply_color_and_filter_in_place(
        &mut img,
        &params.adjustments,
        params.filter,
        params.filter_intensity,
    );
    rasterize_markup_in_place(&mut img, &params.strokes);
    if apply_crop_stage {
        img = apply_crop(&img, params.crop);
    }
    img
}

/// High-quality Lanczos3 resize utility.
pub fn resize_lanczos3(src: &RgbaImage, new_w: u32, new_h: u32) -> RgbaImage {
    let w = new_w.clamp(1, 16_384);
    let h = new_h.clamp(1, 16_384);
    imageops::resize(src, w, h, FilterType::Lanczos3)
}

/// Saves an `RgbaImage` to PNG, JPEG, WebP, or BMP based on file extension.
pub fn save_rgba_to_path(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_owned());

    match ext.as_str() {
        "jpg" | "jpeg" => {
            // Flatten alpha onto white for JPEG
            let rgb = flatten_to_rgb(img, [255, 255, 255]);
            rgb.save_with_format(path, ImageFormat::Jpeg)
                .map_err(|e| format!("Failed to save JPEG: {e}"))
        }
        "bmp" => {
            let rgb = flatten_to_rgb(img, [255, 255, 255]);
            rgb.save_with_format(path, ImageFormat::Bmp)
                .map_err(|e| format!("Failed to save BMP: {e}"))
        }
        "webp" => img
            .save_with_format(path, ImageFormat::WebP)
            .map_err(|e| format!("Failed to save WebP: {e}")),
        _ => img
            .save_with_format(path, ImageFormat::Png)
            .map_err(|e| format!("Failed to save PNG: {e}")),
    }
}

fn flatten_to_rgb(img: &RgbaImage, bg: [u8; 3]) -> image::RgbImage {
    let (w, h) = img.dimensions();
    let mut out = image::RgbImage::new(w, h);
    for (x, y, Rgba([r, g, b, a])) in img.enumerate_pixels() {
        let alpha = *a as f32 / 255.0;
        let inv = 1.0 - alpha;
        let rr = (*r as f32 * alpha + bg[0] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let gg = (*g as f32 * alpha + bg[1] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let bb = (*b as f32 * alpha + bg[2] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        out.put_pixel(x, y, image::Rgb([rr, gg, bb]));
    }
    out
}

/// Generates a non-colliding copy filename like `photo_edited.png` or `photo_edited_2.png`.
pub fn make_copy_path(original: &Path, suffix: &str) -> PathBuf {
    let parent = original.parent().unwrap_or_else(|| Path::new("."));
    let stem = original
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("photo");
    let ext = original
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_owned());
    // GIF/ICO/TIFF edits save cleanly as PNG copies
    let save_ext = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => ext.as_str(),
        _ => "png",
    };

    let first = parent.join(format!("{stem}_{suffix}.{save_ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..=9999 {
        let candidate = parent.join(format!("{stem}_{suffix}_{n}.{save_ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aspect_ratio_crop_fitting() {
        // 16:9 image cropped to Square (1:1) -> full height, centered width = 9/16
        let sq = CropRect::fit_aspect(1.0, 1600, 900);
        assert!((sq.h - 1.0).abs() < 1e-4);
        assert!((sq.w - 9.0 / 16.0).abs() < 1e-4);
        assert!((sq.x - (1.0 - sq.w) * 0.5).abs() < 1e-4);

        // Square image cropped to X cover (3:1) -> full width, height = 1/3
        let xc = CropRect::fit_aspect(AspectPreset::XCover.ratio(1000, 1000).unwrap(), 1000, 1000);
        assert!((xc.w - 1.0).abs() < 1e-4);
        assert!((xc.h - 1.0 / 3.0).abs() < 1e-4);
    }

    #[test]
    fn test_straighten_auto_zoom_bounds_and_no_black_corners() {
        assert!((straighten_auto_zoom(1000.0, 1000.0, 0.0) - 1.0).abs() < 1e-5);
        let z45 = straighten_auto_zoom(1000.0, 1000.0, std::f32::consts::FRAC_PI_4);
        assert!((z45 - std::f32::consts::SQRT_2).abs() < 1e-3);

        // Straighten a solid honey image by 25 deg -> corners must remain solid honey (no black!)
        let solid = RgbaImage::from_pixel(64, 48, Rgba([252, 197, 41, 255]));
        let out = straighten_image(&solid, 25.0);
        assert_eq!(out.dimensions(), (64, 48));
        for &(x, y) in &[(0, 0), (63, 0), (0, 47), (63, 47)] {
            assert_eq!(out.get_pixel(x, y).0, [252, 197, 41, 255]);
        }
    }

    #[test]
    fn test_color_and_filter_pixel_math() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([100, 150, 200, 255]));
        let adj = Adjustments {
            brightness: 50.0,
            ..Default::default()
        };
        apply_color_and_filter_in_place(&mut img, &adj, FilterPreset::Original, 1.0);
        assert!(img.get_pixel(0, 0).0[0] > 100);

        // B&W filter makes R == G == B
        let mut bw_img = RgbaImage::from_pixel(4, 4, Rgba([220, 80, 40, 255]));
        apply_color_and_filter_in_place(
            &mut bw_img,
            &Adjustments::default(),
            FilterPreset::BlackAndWhite,
            1.0,
        );
        let p = bw_img.get_pixel(0, 0).0;
        assert_eq!(p[0], p[1]);
        assert_eq!(p[1], p[2]);

        // Sunlit filter warms reds/greens relative to blues
        let (hr, _, hb) = apply_filter_rgb(0.5, 0.5, 0.5, FilterPreset::Sunlit);
        assert!(hr > hb);
    }

    #[test]
    fn test_markup_rasterization_pen_and_highlighter() {
        let mut img = RgbaImage::from_pixel(40, 40, Rgba([255, 255, 255, 255]));
        let strokes = vec![
            MarkupStroke {
                tool: MarkupTool::Pen,
                color: [0x64, 0x3F, 0x3A],
                radius_norm: 0.08,
                points: vec![[0.2, 0.5], [0.8, 0.5]],
            },
            MarkupStroke {
                tool: MarkupTool::Highlighter,
                color: [0xFC, 0xC5, 0x29],
                radius_norm: 0.10,
                points: vec![[0.5, 0.2], [0.5, 0.25]],
            },
        ];
        rasterize_markup_in_place(&mut img, &strokes);
        // Center of pen stroke should be cocoa
        assert_eq!(img.get_pixel(20, 20).0, [0x64, 0x3F, 0x3A, 255]);
        // Center of highlighter should be translucent blend (not pure white, not pure honey)
        let hi = img.get_pixel(20, 9).0;
        assert!(hi[2] < 255 && hi[2] > 0x29);
    }

    #[test]
    fn test_auto_enhance_and_lanczos3_resize() {
        // Dark flat image -> auto enhance should lift brightness and contrast
        let dark = RgbaImage::from_pixel(32, 32, Rgba([40, 40, 40, 255]));
        let auto = compute_auto_enhance(&dark);
        assert!(auto.brightness > 0.0);
        assert!(auto.contrast > 0.0);

        let resized = resize_lanczos3(&dark, 64, 16);
        assert_eq!(resized.dimensions(), (64, 16));
    }

    #[test]
    fn test_edit_history_undo_redo() {
        let mut hist = EditHistory::default();
        let mut cur = EditParams::default();
        hist.push(cur.clone());
        cur.adjustments.brightness = 40.0;
        assert!(hist.can_undo());
        assert!(hist.undo(&mut cur));
        assert!((cur.adjustments.brightness - 0.0).abs() < 1e-4);
        assert!(hist.can_redo());
        assert!(hist.redo(&mut cur));
        assert!((cur.adjustments.brightness - 40.0).abs() < 1e-4);
    }
}
