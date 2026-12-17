use crate::app::PhotacApp;
use crate::theme::Palette;
use crate::ui::section_heading;
use egui::{
    vec2, Align, Align2, Area, Color32, CornerRadius, Id, Layout, Order, RichText, Sense, Stroke,
    Vec2,
};

pub struct ResizeDialog {
    pub open: bool,
    pub orig_w: u32,
    pub orig_h: u32,
    pub width_str: String,
    pub height_str: String,
    pub lock_aspect: bool,
}

impl Default for ResizeDialog {
    fn default() -> Self {
        Self {
            open: false,
            orig_w: 1,
            orig_h: 1,
            width_str: "1".to_owned(),
            height_str: "1".to_owned(),
            lock_aspect: true,
        }
    }
}

impl ResizeDialog {
    pub fn open_for(&mut self, w: u32, h: u32) {
        self.open = true;
        self.orig_w = w.max(1);
        self.orig_h = h.max(1);
        self.width_str = self.orig_w.to_string();
        self.height_str = self.orig_h.to_string();
        self.lock_aspect = true;
    }

    pub fn parsed_dims(&self) -> (u32, u32) {
        let w = self
            .width_str
            .trim()
            .parse::<u32>()
            .unwrap_or(self.orig_w)
            .clamp(1, 16_384);
        let h = self
            .height_str
            .trim()
            .parse::<u32>()
            .unwrap_or(self.orig_h)
            .clamp(1, 16_384);
        (w, h)
    }

    pub fn apply_percent(&mut self, pct: f32) {
        let nw = ((self.orig_w as f32 * pct).round() as u32).clamp(1, 16_384);
        let nh = ((self.orig_h as f32 * pct).round() as u32).clamp(1, 16_384);
        self.width_str = nw.to_string();
        self.height_str = nh.to_string();
    }
}

impl PhotacApp {
    pub(crate) fn draw_resize_modal(&mut self, ctx: &egui::Context, palette: &Palette) {
        if !self.resize_dialog.open {
            return;
        }

        let screen = ctx.content_rect();
        let scrim = ctx.layer_painter(egui::LayerId::new(
            Order::Middle,
            Id::new("photac_resize_scrim"),
        ));
        scrim.rect_filled(
            screen,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0x1C, 0x15, 0x14, 115),
        );

        let mut do_save = false;
        let mut do_close = false;

        Area::new(Id::new("photac_resize_modal"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .order(Order::Tooltip)
            .fade_in(false)
            .show(ctx, |ui| {
                let card_size = vec2(380.0, 278.0);
                let (outer_rect, _) = ui.allocate_exact_size(card_size, Sense::hover());

                ui.painter().rect(
                    outer_rect,
                    CornerRadius::same(2),
                    palette.surface,
                    Stroke::new(1.0_f32, palette.border),
                    egui::StrokeKind::Inside,
                );

                let inner = outer_rect.shrink(20.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    section_heading(ui, "Resize Image (Lanczos3)", palette);
                    ui.label(
                        RichText::new(format!(
                            "Original: {} × {} px",
                            self.resize_dialog.orig_w, self.resize_dialog.orig_h
                        ))
                        .size(12.0)
                        .monospace()
                        .color(palette.text_muted),
                    );
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Width")
                                .size(12.5)
                                .color(palette.text_primary),
                        );
                        let w_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.resize_dialog.width_str)
                                .desired_width(86.0),
                        );
                        if w_resp.changed() && self.resize_dialog.lock_aspect {
                            if let Ok(nw) = self.resize_dialog.width_str.trim().parse::<u32>() {
                                let ratio = self.resize_dialog.orig_h as f32
                                    / self.resize_dialog.orig_w.max(1) as f32;
                                let nh = ((nw as f32 * ratio).round() as u32).max(1);
                                self.resize_dialog.height_str = nh.to_string();
                            }
                        }

                        ui.label(RichText::new("×").size(14.0).color(palette.text_muted));

                        ui.label(
                            RichText::new("Height")
                                .size(12.5)
                                .color(palette.text_primary),
                        );
                        let h_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.resize_dialog.height_str)
                                .desired_width(86.0),
                        );
                        if h_resp.changed() && self.resize_dialog.lock_aspect {
                            if let Ok(nh) = self.resize_dialog.height_str.trim().parse::<u32>() {
                                let ratio = self.resize_dialog.orig_w as f32
                                    / self.resize_dialog.orig_h.max(1) as f32;
                                let nw = ((nh as f32 * ratio).round() as u32).max(1);
                                self.resize_dialog.width_str = nw.to_string();
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.checkbox(&mut self.resize_dialog.lock_aspect, "Lock aspect ratio");
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for &(label, pct) in &[
                            ("25%", 0.25_f32),
                            ("50%", 0.50),
                            ("75%", 0.75),
                            ("150%", 1.50),
                            ("200%", 2.00),
                        ] {
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .monospace()
                                    .color(palette.text_primary),
                            )
                            .fill(palette.surface_elevated)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(vec2(58.0, 26.0));
                            if ui.add(btn).clicked() {
                                self.resize_dialog.apply_percent(pct);
                            }
                        }
                    });

                    ui.add_space(16.0);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let save_btn = egui::Button::new(
                            RichText::new("Save resized copy")
                                .size(13.0)
                                .strong()
                                .color(palette.text_on_strong),
                        )
                        .fill(palette.border_strong)
                        .stroke(Stroke::new(1.5_f32, palette.accent_primary))
                        .corner_radius(CornerRadius::same(12))
                        .min_size(vec2(148.0, 34.0));
                        if ui.add(save_btn).clicked() {
                            do_save = true;
                        }

                        let cancel_btn = egui::Button::new(
                            RichText::new("Cancel")
                                .size(12.5)
                                .color(palette.text_primary),
                        )
                        .fill(palette.surface_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(12))
                        .min_size(vec2(76.0, 34.0));
                        if ui.add(cancel_btn).clicked() {
                            do_close = true;
                        }
                    });
                });
            });

        if do_save {
            self.execute_resize_save(ctx);
        } else if do_close {
            self.resize_dialog.open = false;
        }
    }
}
