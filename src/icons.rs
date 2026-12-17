use crate::theme::Palette;
use egui::{
    pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    CatLogo,
    Paw,
    OpenFolder,
    Prev,
    Next,
    ZoomIn,
    ZoomOut,
    FitWindow,
    ActualSize,
    RotateLeft,
    RotateRight,
    FlipH,
    FlipV,
    Play,
    Pause,
    Slideshow,
    Filmstrip,
    Info,
    Copy,
    Trash,
    Wallpaper,
    Explorer,
    Rename,
    Sun,
    Moon,
    Pin,
    Fullscreen,
    Edit,
    Undo,
    Redo,
    Resize,
    Print,
    SaveAs,
    More,
}

/// Renders a crisp, flat square icon button (28x28) with subtle rectangular hover/active states.
pub fn icon_button(
    ui: &mut Ui,
    kind: IconKind,
    tooltip: &str,
    active: bool,
    palette: &Palette,
) -> Response {
    let size = vec2(28.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = if active {
            palette.surface_elevated
        } else if hovered {
            palette.surface_hover
        } else {
            Color32::TRANSPARENT
        };

        let fg = if active {
            palette.accent_primary
        } else {
            palette.text_primary
        };

        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(2), bg);
        }
        if active {
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );
            // Crisp 2px bottom accent indicator for active toggles
            painter.line_segment(
                [
                    pos2(rect.left() + 4.0, rect.bottom() - 1.0),
                    pos2(rect.right() - 4.0, rect.bottom() - 1.0),
                ],
                Stroke::new(2.0_f32, palette.accent_primary),
            );
        } else if hovered {
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );
        }

        paint_icon(painter, rect.shrink(6.0), kind, fg, palette.accent_primary);
    }

    response.on_hover_text(tooltip)
}

pub fn paint_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32, accent: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.2_f32, color);

    match kind {
        IconKind::CatLogo => {
            // Minimalist cat head with perked ears & warm honey inner ears
            let head = [
                pos2(c.x - r * 0.78, c.y + r * 0.65),
                pos2(c.x - r * 0.82, c.y - r * 0.15),
                pos2(c.x - r * 0.65, c.y - r * 0.85), // left ear tip
                pos2(c.x - r * 0.22, c.y - r * 0.42),
                pos2(c.x + r * 0.22, c.y - r * 0.42),
                pos2(c.x + r * 0.65, c.y - r * 0.85), // right ear tip
                pos2(c.x + r * 0.82, c.y - r * 0.15),
                pos2(c.x + r * 0.78, c.y + r * 0.65),
                pos2(c.x, c.y + r * 0.85),
            ];
            painter.add(Shape::closed_line(head.to_vec(), stroke));
            // Honey inner ear accents
            painter.circle_filled(pos2(c.x - r * 0.48, c.y - r * 0.45), r * 0.13, accent);
            painter.circle_filled(pos2(c.x + r * 0.48, c.y - r * 0.45), r * 0.13, accent);
            // Eyes
            painter.circle_filled(pos2(c.x - r * 0.30, c.y + r * 0.10), r * 0.11, color);
            painter.circle_filled(pos2(c.x + r * 0.30, c.y + r * 0.10), r * 0.11, color);
            // Tiny nose
            painter.circle_filled(pos2(c.x, c.y + r * 0.32), r * 0.08, accent);
        }
        IconKind::Paw => {
            // Main pad (shifted slightly upward for optical vertical centering)
            painter.circle_filled(pos2(c.x, c.y + r * 0.22), r * 0.35, color);
            // Four toe beans
            let toes = [(-0.52, -0.10), (-0.20, -0.43), (0.20, -0.43), (0.52, -0.10)];
            for (dx, dy) in toes {
                painter.circle_filled(pos2(c.x + r * dx, c.y + r * dy), r * 0.17, color);
            }
        }
        IconKind::OpenFolder => {
            let folder = [
                pos2(c.x - r * 0.85, c.y - r * 0.55),
                pos2(c.x - r * 0.25, c.y - r * 0.55),
                pos2(c.x - r * 0.05, c.y - r * 0.30),
                pos2(c.x + r * 0.85, c.y - r * 0.30),
                pos2(c.x + r * 0.85, c.y + r * 0.65),
                pos2(c.x - r * 0.85, c.y + r * 0.65),
            ];
            painter.add(Shape::closed_line(folder.to_vec(), stroke));
        }
        IconKind::Prev => {
            painter.line_segment(
                [
                    pos2(c.x + r * 0.30, c.y - r * 0.65),
                    pos2(c.x - r * 0.35, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.35, c.y),
                    pos2(c.x + r * 0.30, c.y + r * 0.65),
                ],
                stroke,
            );
        }
        IconKind::Next => {
            painter.line_segment(
                [
                    pos2(c.x - r * 0.30, c.y - r * 0.65),
                    pos2(c.x + r * 0.35, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.35, c.y),
                    pos2(c.x - r * 0.30, c.y + r * 0.65),
                ],
                stroke,
            );
        }
        IconKind::ZoomIn => {
            let glass_c = pos2(c.x - r * 0.12, c.y - r * 0.12);
            let gr = r * 0.56;
            painter.circle_stroke(glass_c, gr, stroke);
            painter.line_segment(
                [
                    pos2(glass_c.x + gr * 0.72, glass_c.y + gr * 0.72),
                    pos2(c.x + r * 0.82, c.y + r * 0.82),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(glass_c.x - gr * 0.45, glass_c.y),
                    pos2(glass_c.x + gr * 0.45, glass_c.y),
                ],
                thin,
            );
            painter.line_segment(
                [
                    pos2(glass_c.x, glass_c.y - gr * 0.45),
                    pos2(glass_c.x, glass_c.y + gr * 0.45),
                ],
                thin,
            );
        }
        IconKind::ZoomOut => {
            let glass_c = pos2(c.x - r * 0.12, c.y - r * 0.12);
            let gr = r * 0.56;
            painter.circle_stroke(glass_c, gr, stroke);
            painter.line_segment(
                [
                    pos2(glass_c.x + gr * 0.72, glass_c.y + gr * 0.72),
                    pos2(c.x + r * 0.82, c.y + r * 0.82),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(glass_c.x - gr * 0.45, glass_c.y),
                    pos2(glass_c.x + gr * 0.45, glass_c.y),
                ],
                thin,
            );
        }
        IconKind::FitWindow => {
            let d = r * 0.72;
            let l = r * 0.35;
            // Four corner brackets
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = pos2(c.x + sx * d, c.y + sy * d);
                painter.line_segment([corner, pos2(corner.x - sx * l, corner.y)], stroke);
                painter.line_segment([corner, pos2(corner.x, corner.y - sy * l)], stroke);
            }
        }
        IconKind::ActualSize => {
            // "1:1" minimal bars
            let h = r * 0.55;
            painter.line_segment(
                [pos2(c.x - r * 0.50, c.y - h), pos2(c.x - r * 0.50, c.y + h)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x + r * 0.50, c.y - h), pos2(c.x + r * 0.50, c.y + h)],
                stroke,
            );
            painter.circle_filled(pos2(c.x, c.y - r * 0.22), r * 0.11, color);
            painter.circle_filled(pos2(c.x, c.y + r * 0.22), r * 0.11, color);
        }
        IconKind::RotateLeft => {
            draw_arc(painter, c, r * 0.65, -0.4, 4.1, stroke);
            let tip = pos2(c.x - r * 0.62, c.y - r * 0.25);
            painter.line_segment([tip, pos2(tip.x + r * 0.05, tip.y - r * 0.40)], stroke);
            painter.line_segment([tip, pos2(tip.x + r * 0.42, tip.y + r * 0.05)], stroke);
        }
        IconKind::RotateRight => {
            draw_arc(painter, c, r * 0.65, 2.1, 6.6, stroke);
            let tip = pos2(c.x + r * 0.62, c.y - r * 0.25);
            painter.line_segment([tip, pos2(tip.x - r * 0.05, tip.y - r * 0.40)], stroke);
            painter.line_segment([tip, pos2(tip.x - r * 0.42, tip.y + r * 0.05)], stroke);
        }
        IconKind::FlipH => {
            painter.line_segment([pos2(c.x, c.y - r * 0.78), pos2(c.x, c.y + r * 0.78)], thin);
            let left = vec![
                pos2(c.x - r * 0.25, c.y - r * 0.50),
                pos2(c.x - r * 0.80, c.y),
                pos2(c.x - r * 0.25, c.y + r * 0.50),
            ];
            painter.add(Shape::convex_polygon(left, color, Stroke::NONE));
            let right = vec![
                pos2(c.x + r * 0.25, c.y - r * 0.50),
                pos2(c.x + r * 0.80, c.y),
                pos2(c.x + r * 0.25, c.y + r * 0.50),
            ];
            painter.add(Shape::closed_line(right, thin));
        }
        IconKind::FlipV => {
            painter.line_segment([pos2(c.x - r * 0.78, c.y), pos2(c.x + r * 0.78, c.y)], thin);
            let top = vec![
                pos2(c.x - r * 0.50, c.y - r * 0.25),
                pos2(c.x, c.y - r * 0.80),
                pos2(c.x + r * 0.50, c.y - r * 0.25),
            ];
            painter.add(Shape::convex_polygon(top, color, Stroke::NONE));
            let bottom = vec![
                pos2(c.x - r * 0.50, c.y + r * 0.25),
                pos2(c.x, c.y + r * 0.80),
                pos2(c.x + r * 0.50, c.y + r * 0.25),
            ];
            painter.add(Shape::closed_line(bottom, thin));
        }
        IconKind::Play => {
            let tri = vec![
                pos2(c.x - r * 0.42, c.y - r * 0.62),
                pos2(c.x + r * 0.65, c.y),
                pos2(c.x - r * 0.42, c.y + r * 0.62),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        IconKind::Pause => {
            let w = r * 0.24;
            let h = r * 0.62;
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x - r * 0.30, c.y), vec2(w, h * 2.0)),
                CornerRadius::same(2),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(pos2(c.x + r * 0.30, c.y), vec2(w, h * 2.0)),
                CornerRadius::same(2),
                color,
            );
        }
        IconKind::Slideshow => {
            let frame = Rect::from_center_size(c, vec2(r * 1.65, r * 1.25));
            painter.rect_stroke(
                frame,
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            let tri = vec![
                pos2(c.x - r * 0.18, c.y - r * 0.30),
                pos2(c.x + r * 0.32, c.y),
                pos2(c.x - r * 0.18, c.y + r * 0.30),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        IconKind::Filmstrip => {
            let outer = Rect::from_center_size(c, vec2(r * 1.65, r * 1.20));
            painter.rect_stroke(
                outer,
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            let x1 = c.x - r * 0.28;
            let x2 = c.x + r * 0.28;
            painter.line_segment([pos2(x1, outer.top()), pos2(x1, outer.bottom())], thin);
            painter.line_segment([pos2(x2, outer.top()), pos2(x2, outer.bottom())], thin);
        }
        IconKind::Info => {
            painter.circle_stroke(c, r * 0.78, stroke);
            painter.circle_filled(pos2(c.x, c.y - r * 0.32), r * 0.11, color);
            painter.line_segment(
                [pos2(c.x, c.y - r * 0.05), pos2(c.x, c.y + r * 0.42)],
                stroke,
            );
        }
        IconKind::Copy => {
            let back = Rect::from_min_max(
                pos2(c.x - r * 0.65, c.y - r * 0.70),
                pos2(c.x + r * 0.25, c.y + r * 0.30),
            );
            let front = Rect::from_min_max(
                pos2(c.x - r * 0.20, c.y - r * 0.25),
                pos2(c.x + r * 0.70, c.y + r * 0.75),
            );
            painter.rect_stroke(back, CornerRadius::same(2), thin, egui::StrokeKind::Inside);
            painter.rect_stroke(
                front,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        IconKind::Trash => {
            painter.line_segment(
                [
                    pos2(c.x - r * 0.70, c.y - r * 0.45),
                    pos2(c.x + r * 0.70, c.y - r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.25, c.y - r * 0.72),
                    pos2(c.x + r * 0.25, c.y - r * 0.72),
                ],
                stroke,
            );
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.52, c.y - r * 0.42),
                pos2(c.x + r * 0.52, c.y + r * 0.75),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.18, c.y - r * 0.15),
                    pos2(c.x - r * 0.18, c.y + r * 0.48),
                ],
                thin,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.18, c.y - r * 0.15),
                    pos2(c.x + r * 0.18, c.y + r * 0.48),
                ],
                thin,
            );
        }
        IconKind::Wallpaper => {
            let frame = Rect::from_center_size(c, vec2(r * 1.65, r * 1.30));
            painter.rect_stroke(
                frame,
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(pos2(c.x - r * 0.35, c.y - r * 0.20), r * 0.16, accent);
            let mtn = [
                pos2(frame.left() + 2.0, frame.bottom() - 2.0),
                pos2(c.x - r * 0.05, c.y + r * 0.05),
                pos2(c.x + r * 0.22, c.y + r * 0.30),
                pos2(c.x + r * 0.45, c.y - r * 0.05),
                pos2(frame.right() - 2.0, frame.bottom() - 2.0),
            ];
            painter.add(Shape::line(mtn.to_vec(), thin));
        }
        IconKind::Explorer => {
            let box_r = Rect::from_center_size(c, vec2(r * 1.45, r * 1.35));
            painter.rect_stroke(box_r, CornerRadius::same(3), thin, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    pos2(c.x - r * 0.10, c.y + r * 0.10),
                    pos2(c.x + r * 0.65, c.y - r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.20, c.y - r * 0.65),
                    pos2(c.x + r * 0.65, c.y - r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.65, c.y - r * 0.65),
                    pos2(c.x + r * 0.65, c.y - r * 0.20),
                ],
                stroke,
            );
        }
        IconKind::Rename => {
            painter.line_segment(
                [
                    pos2(c.x - r * 0.65, c.y + r * 0.65),
                    pos2(c.x + r * 0.55, c.y - r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.72, c.y + r * 0.72),
                    pos2(c.x - r * 0.35, c.y + r * 0.65),
                ],
                thin,
            );
        }
        IconKind::Sun => {
            painter.circle_filled(c, r * 0.38, accent);
            painter.circle_stroke(c, r * 0.38, thin);
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let (s, cs) = angle.sin_cos();
                painter.line_segment(
                    [
                        pos2(c.x + cs * r * 0.58, c.y + s * r * 0.58),
                        pos2(c.x + cs * r * 0.85, c.y + s * r * 0.85),
                    ],
                    thin,
                );
            }
        }
        IconKind::Moon => {
            draw_arc(painter, c, r * 0.62, 0.7, 5.1, stroke);
            draw_arc(
                painter,
                pos2(c.x + r * 0.28, c.y - r * 0.18),
                r * 0.45,
                1.3,
                4.4,
                thin,
            );
        }
        IconKind::Pin => {
            painter.circle_stroke(pos2(c.x, c.y - r * 0.30), r * 0.36, stroke);
            painter.line_segment(
                [pos2(c.x, c.y + r * 0.06), pos2(c.x, c.y + r * 0.78)],
                stroke,
            );
        }
        IconKind::Fullscreen => {
            let d = r * 0.72;
            let l = r * 0.32;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let p = pos2(c.x + sx * d, c.y + sy * d);
                painter.line_segment([p, pos2(p.x - sx * l, p.y)], stroke);
                painter.line_segment([p, pos2(p.x, p.y - sy * l)], stroke);
            }
        }
        IconKind::Edit => {
            // Universally recognizable edit icon: open frame + diagonal pencil
            let frame = [
                pos2(c.x + r * 0.05, c.y - r * 0.58),
                pos2(c.x - r * 0.72, c.y - r * 0.58),
                pos2(c.x - r * 0.72, c.y + r * 0.72),
                pos2(c.x + r * 0.58, c.y + r * 0.72),
                pos2(c.x + r * 0.58, c.y - r * 0.05),
            ];
            painter.add(Shape::line(frame.to_vec(), stroke));

            // Diagonal pencil body with honey accent fill and crisp outline
            let pencil = vec![
                pos2(c.x + r * 0.42, c.y - r * 0.78),
                pos2(c.x + r * 0.78, c.y - r * 0.42),
                pos2(c.x + r * 0.06, c.y + r * 0.30),
                pos2(c.x - r * 0.34, c.y + r * 0.34),
                pos2(c.x - r * 0.30, c.y - r * 0.06),
            ];
            painter.add(Shape::convex_polygon(
                pencil.clone(),
                accent.gamma_multiply(0.35),
                Stroke::NONE,
            ));
            painter.add(Shape::closed_line(pencil, stroke));
            // Accent nib tip
            painter.circle_filled(pos2(c.x - r * 0.24, c.y + r * 0.24), r * 0.11, accent);
        }
        IconKind::Undo => {
            draw_arc(
                painter,
                pos2(c.x + r * 0.08, c.y + r * 0.18),
                r * 0.56,
                -2.5,
                0.5,
                stroke,
            );
            let tip = pos2(c.x - r * 0.48, c.y - r * 0.15);
            painter.line_segment([tip, pos2(tip.x + r * 0.42, tip.y - r * 0.05)], stroke);
            painter.line_segment([tip, pos2(tip.x + r * 0.05, tip.y - r * 0.42)], stroke);
        }
        IconKind::Redo => {
            draw_arc(
                painter,
                pos2(c.x - r * 0.08, c.y + r * 0.18),
                r * 0.56,
                2.6,
                5.6,
                stroke,
            );
            let tip = pos2(c.x + r * 0.48, c.y - r * 0.15);
            painter.line_segment([tip, pos2(tip.x - r * 0.42, tip.y - r * 0.05)], stroke);
            painter.line_segment([tip, pos2(tip.x - r * 0.05, tip.y - r * 0.42)], stroke);
        }
        IconKind::Resize => {
            let outer = Rect::from_center_size(c, vec2(r * 1.55, r * 1.35));
            painter.rect_stroke(outer, CornerRadius::same(2), thin, egui::StrokeKind::Inside);
            let inner = Rect::from_min_max(
                pos2(outer.left() + 2.0, c.y - r * 0.05),
                pos2(c.x + r * 0.08, outer.bottom() - 2.0),
            );
            painter.rect_filled(inner, CornerRadius::same(1), accent);
            painter.line_segment(
                [
                    pos2(c.x + r * 0.10, c.y - r * 0.10),
                    pos2(outer.right() - 2.5, outer.top() + 2.5),
                ],
                stroke,
            );
        }
        IconKind::Print => {
            let body = Rect::from_center_size(pos2(c.x, c.y + r * 0.10), vec2(r * 1.55, r * 0.78));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            let top_paper = Rect::from_min_max(
                pos2(c.x - r * 0.45, c.y - r * 0.72),
                pos2(c.x + r * 0.45, body.top()),
            );
            painter.rect_stroke(
                top_paper,
                CornerRadius::same(1),
                thin,
                egui::StrokeKind::Inside,
            );
            let bot_paper = Rect::from_min_max(
                pos2(c.x - r * 0.42, c.y + r * 0.25),
                pos2(c.x + r * 0.42, c.y + r * 0.78),
            );
            painter.rect_stroke(
                bot_paper,
                CornerRadius::same(1),
                thin,
                egui::StrokeKind::Inside,
            );
        }
        IconKind::SaveAs => {
            let outer = Rect::from_center_size(c, vec2(r * 1.50, r * 1.50));
            painter.rect_stroke(
                outer,
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            let top = Rect::from_min_max(
                pos2(outer.left() + r * 0.30, outer.top() + 1.0),
                pos2(outer.right() - r * 0.30, c.y - r * 0.10),
            );
            painter.rect_stroke(top, CornerRadius::same(1), thin, egui::StrokeKind::Inside);
            let bot = Rect::from_min_max(
                pos2(outer.left() + r * 0.28, c.y + r * 0.15),
                pos2(outer.right() - r * 0.28, outer.bottom() - 1.5),
            );
            painter.rect_filled(bot, CornerRadius::same(1), accent);
        }
        IconKind::More => {
            for dx in [-0.52_f32, 0.0, 0.52] {
                painter.circle_filled(pos2(c.x + r * dx, c.y), r * 0.15, color);
            }
        }
    }
}

fn draw_arc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    stroke: Stroke,
) {
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_rad + (end_rad - start_rad) * t;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

/// Draws a charming, cozy cat mascot illustration for the empty state landing screen.
pub fn paint_cozy_cat_mascot(painter: &Painter, center: Pos2, scale: f32, palette: &Palette) {
    let s = scale;
    let ink = Stroke::new(2.4_f32, palette.text_primary);
    let soft_fill = palette.surface_elevated;
    let ear_inner = palette.accent_primary;
    let blush = palette.accent_secondary.gamma_multiply(0.32);

    // Warm sunlit halo behind the cat
    painter.circle_filled(
        pos2(center.x, center.y + 4.0 * s),
        46.0 * s,
        palette
            .accent_primary
            .gamma_multiply(if palette.is_dark { 0.14 } else { 0.25 }),
    );

    // Ears (left & right triangles)
    let left_ear = vec![
        pos2(center.x - 32.0 * s, center.y - 6.0 * s),
        pos2(center.x - 28.0 * s, center.y - 42.0 * s),
        pos2(center.x - 6.0 * s, center.y - 24.0 * s),
    ];
    let right_ear = vec![
        pos2(center.x + 32.0 * s, center.y - 6.0 * s),
        pos2(center.x + 28.0 * s, center.y - 42.0 * s),
        pos2(center.x + 6.0 * s, center.y - 24.0 * s),
    ];
    painter.add(Shape::convex_polygon(left_ear.clone(), soft_fill, ink));
    painter.add(Shape::convex_polygon(right_ear.clone(), soft_fill, ink));

    // Honey inner ears
    let left_inner = vec![
        pos2(center.x - 26.0 * s, center.y - 12.0 * s),
        pos2(center.x - 24.0 * s, center.y - 33.0 * s),
        pos2(center.x - 11.0 * s, center.y - 21.0 * s),
    ];
    let right_inner = vec![
        pos2(center.x + 26.0 * s, center.y - 12.0 * s),
        pos2(center.x + 24.0 * s, center.y - 33.0 * s),
        pos2(center.x + 11.0 * s, center.y - 21.0 * s),
    ];
    painter.add(Shape::convex_polygon(left_inner, ear_inner, Stroke::NONE));
    painter.add(Shape::convex_polygon(right_inner, ear_inner, Stroke::NONE));

    // Rounded head
    let head_rect =
        Rect::from_center_size(pos2(center.x, center.y + 4.0 * s), vec2(72.0 * s, 58.0 * s));
    painter.rect(
        head_rect,
        CornerRadius::same((28.0 * s) as u8),
        soft_fill,
        ink,
        egui::StrokeKind::Middle,
    );

    // Happy sleepy curved eyes (^ ^)
    draw_arc(
        painter,
        pos2(center.x - 14.0 * s, center.y + 4.0 * s),
        6.5 * s,
        std::f32::consts::PI + 0.3,
        std::f32::consts::TAU - 0.3,
        ink,
    );
    draw_arc(
        painter,
        pos2(center.x + 14.0 * s, center.y + 4.0 * s),
        6.5 * s,
        std::f32::consts::PI + 0.3,
        std::f32::consts::TAU - 0.3,
        ink,
    );

    // Rosy cheeks
    painter.circle_filled(
        pos2(center.x - 22.0 * s, center.y + 11.0 * s),
        5.5 * s,
        blush,
    );
    painter.circle_filled(
        pos2(center.x + 22.0 * s, center.y + 11.0 * s),
        5.5 * s,
        blush,
    );

    // Nose & `:3` mouth
    let nose = vec![
        pos2(center.x - 3.5 * s, center.y + 9.0 * s),
        pos2(center.x + 3.5 * s, center.y + 9.0 * s),
        pos2(center.x, center.y + 13.0 * s),
    ];
    painter.add(Shape::convex_polygon(
        nose,
        palette.accent_secondary,
        Stroke::NONE,
    ));
    draw_arc(
        painter,
        pos2(center.x - 4.5 * s, center.y + 14.0 * s),
        4.5 * s,
        0.2,
        std::f32::consts::PI - 0.2,
        Stroke::new(1.8_f32, palette.text_primary),
    );
    draw_arc(
        painter,
        pos2(center.x + 4.5 * s, center.y + 14.0 * s),
        4.5 * s,
        0.2,
        std::f32::consts::PI - 0.2,
        Stroke::new(1.8_f32, palette.text_primary),
    );

    // Whiskers
    let w_stroke = Stroke::new(1.6_f32, palette.text_muted);
    for dy in [-3.0_f32, 3.5] {
        painter.line_segment(
            [
                pos2(center.x - 30.0 * s, center.y + (6.0 + dy) * s),
                pos2(center.x - 46.0 * s, center.y + (4.0 + dy * 1.4) * s),
            ],
            w_stroke,
        );
        painter.line_segment(
            [
                pos2(center.x + 30.0 * s, center.y + (6.0 + dy) * s),
                pos2(center.x + 46.0 * s, center.y + (4.0 + dy * 1.4) * s),
            ],
            w_stroke,
        );
    }

    // Two little paws resting on the bottom rim
    for sx in [-1.0_f32, 1.0] {
        let px = center.x + sx * 22.0 * s;
        let py = center.y + 33.0 * s;
        painter.circle(pos2(px, py), 8.5 * s, soft_fill, ink);
        painter.circle_filled(pos2(px, py + 1.5 * s), 3.0 * s, ear_inner);
    }
}
