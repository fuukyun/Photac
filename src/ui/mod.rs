pub mod editor_ui;
pub mod resize_modal;
pub mod viewer;

use crate::theme::Palette;
use egui::{pos2, vec2, Color32, CornerRadius, FontId, Painter, Rect, RichText, Sense, Stroke, Ui};

pub fn section_heading(ui: &mut Ui, title: &str, palette: &Palette) {
    ui.label(
        RichText::new(title)
            .size(13.0)
            .strong()
            .color(palette.text_primary),
    );
    let rect = ui.available_rect_before_wrap();
    let line_y = rect.top() + 1.0;
    ui.painter().line_segment(
        [pos2(rect.left(), line_y), pos2(rect.left() + 42.0, line_y)],
        Stroke::new(3.0_f32, palette.accent_primary),
    );
    ui.add_space(6.0);
}

pub fn kv_row(ui: &mut Ui, key: &str, value: &str, palette: &Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("{key}:"))
                .size(12.0)
                .color(palette.text_muted),
        );
        ui.label(RichText::new(value).size(12.0).color(palette.text_primary));
    });
}

/// Computes the origin at which to paint `galley` so its visible ink (`mesh_bounds`)
/// is dead-center inside `rect`.
pub fn centered_galley_pos(rect: Rect, galley: &egui::Galley) -> egui::Pos2 {
    let bounds = galley.mesh_bounds;
    if bounds.is_positive() {
        pos2(
            (rect.center().x - bounds.center().x).round(),
            (rect.center().y - bounds.center().y).round(),
        )
    } else {
        pos2(
            (rect.center().x - galley.size().x * 0.5).round(),
            (rect.center().y - galley.size().y * 0.5).round(),
        )
    }
}

/// Renders a fixed-width single-line label whose visible ink is vertically centered in `height`.
pub fn fixed_tabular_cell(
    ui: &mut Ui,
    text: &str,
    font_id: FontId,
    text_color: Color32,
    min_width: f32,
    height: f32,
) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id, text_color);
    let bounds = galley.mesh_bounds;
    let text_w = if bounds.is_positive() {
        bounds.width().ceil()
    } else {
        galley.size().x.ceil()
    };
    let width = text_w.max(min_width);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let text_pos = centered_galley_pos(rect, &galley);
        ui.painter().galley(text_pos, galley, text_color);
    }
}

/// Renders a crisp flat rectangular segment with optional border, fixed minimum width,
/// and optically centered text.
#[allow(clippy::too_many_arguments)]
pub fn rect_segment(
    ui: &mut Ui,
    text: &str,
    font_id: FontId,
    fill: Color32,
    border: Option<Color32>,
    text_color: Color32,
    min_width: f32,
    height: f32,
    pad_x: f32,
) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id, text_color);
    let text_w = if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds.width()
    } else {
        galley.size().x
    };
    let width = (text_w + pad_x * 2.0).ceil().max(min_width);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(2), fill);
        if let Some(border_col) = border {
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, border_col),
                egui::StrokeKind::Inside,
            );
        }
        let text_pos = centered_galley_pos(rect, &galley);
        painter.galley(text_pos, galley, text_color);
    }
}

/// Truncates `text` with a trailing `...` so its rendered width fits within `max_width`.
pub fn truncate_text_to_width(
    painter: &Painter,
    text: &str,
    font_id: &FontId,
    max_width: f32,
) -> String {
    let full = painter.layout_no_wrap(text.to_owned(), font_id.clone(), Color32::WHITE);
    if full.size().x <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect::<String>() + "...";
        let g = painter.layout_no_wrap(candidate, font_id.clone(), Color32::WHITE);
        if g.size().x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        "...".to_owned()
    } else {
        chars[..lo].iter().collect::<String>() + "..."
    }
}

/// Renders a crisp 1px centered vertical hairline divider inside a horizontal bar.
pub fn toolbar_separator(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let x = rect.center().x.round() + 0.5;
        ui.painter().line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0_f32, palette.border),
        );
    }
}

pub fn draw_checkerboard(painter: &Painter, rect: Rect, palette: &Palette) {
    let tile = 14.0;
    let clipped = painter.with_clip_rect(rect);
    clipped.rect_filled(rect, CornerRadius::ZERO, palette.checker_light);
    let cols = (rect.width() / tile).ceil() as i32;
    let rows = (rect.height() / tile).ceil() as i32;
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 1 {
                let r = Rect::from_min_size(
                    pos2(
                        rect.left() + col as f32 * tile,
                        rect.top() + row as f32 * tile,
                    ),
                    vec2(tile, tile),
                );
                clipped.rect_filled(r, CornerRadius::ZERO, palette.checker_dark);
            }
        }
    }
}
