use crate::app::PhotacApp;
use crate::editor::{
    compute_auto_enhance, make_working_buffer, render_edit_pipeline, rgba_to_color_image,
    Adjustments, AspectPreset, CropRect, EditHistory, EditParams, EditorTab, FilterPreset,
    MarkupStroke, MarkupTool, MARKUP_SWATCHES, PREVIEW_MAX_EDGE,
};
use crate::icons::{icon_button, paint_icon, IconKind};
use crate::theme::Palette;
use crate::ui::{draw_checkerboard, rect_segment, section_heading, toolbar_separator};
use egui::{
    pos2, vec2, Align, Align2, Area, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout,
    Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Shadow, Stroke, TextureHandle,
    TextureOptions, Ui,
};
use image::RgbaImage;

pub const EDITOR_SIDEBAR_WIDTH: f32 = 310.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Top,
    Bottom,
    Left,
    Right,
    Move,
}

pub struct EditSession {
    pub active_tab: EditorTab,
    pub params: EditParams,
    pub history: EditHistory,
    pub working_base: RgbaImage,
    pub original_tex: TextureHandle,
    pub preview_tex: Option<TextureHandle>,
    pub preview_size: (u32, u32),
    pub preview_dirty: bool,
    pub last_applied_crop_stage: bool,

    pub dragging_handle: Option<CropHandle>,
    pub drag_start_crop: CropRect,
    pub drag_start_pointer: Pos2,

    pub slider_drag_snapshot: Option<EditParams>,

    pub markup_tool: MarkupTool,
    pub markup_color: [u8; 3],
    pub markup_size: f32,
    pub active_stroke: Option<MarkupStroke>,

    pub save_menu_open: bool,
    pub comparing_original: bool,
}

impl EditSession {
    pub fn new(full_rgba: &RgbaImage, ctx: &egui::Context) -> Self {
        let working_base = make_working_buffer(full_rgba, PREVIEW_MAX_EDGE);
        let (w, h) = working_base.dimensions();
        let original_tex = ctx.load_texture(
            "photac_edit_orig",
            rgba_to_color_image(&working_base),
            TextureOptions::LINEAR,
        );
        Self {
            active_tab: EditorTab::Crop,
            params: EditParams::default(),
            history: EditHistory::default(),
            working_base,
            original_tex,
            preview_tex: None,
            preview_size: (w, h),
            preview_dirty: true,
            last_applied_crop_stage: false,
            dragging_handle: None,
            drag_start_crop: CropRect::full(),
            drag_start_pointer: Pos2::ZERO,
            slider_drag_snapshot: None,
            markup_tool: MarkupTool::Pen,
            markup_color: MARKUP_SWATCHES[2].1,
            markup_size: 8.0,
            active_stroke: None,
            save_menu_open: false,
            comparing_original: false,
        }
    }

    pub fn ensure_preview(&mut self, ctx: &egui::Context) {
        let apply_crop_stage = self.active_tab != EditorTab::Crop;
        if !self.preview_dirty
            && self.preview_tex.is_some()
            && self.last_applied_crop_stage == apply_crop_stage
        {
            return;
        }
        let mut params_for_render = self.params.clone();
        if let Some(ref active) = self.active_stroke {
            params_for_render.strokes.push(active.clone());
        }
        let rendered =
            render_edit_pipeline(&self.working_base, &params_for_render, apply_crop_stage);
        let (w, h) = rendered.dimensions();
        let color_img = rgba_to_color_image(&rendered);
        match self.preview_tex {
            Some(ref mut tex) if self.preview_size == (w, h) => {
                tex.set(color_img, TextureOptions::LINEAR);
            }
            _ => {
                self.preview_tex = Some(ctx.load_texture(
                    "photac_edit_preview",
                    color_img,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.preview_size = (w, h);
        self.preview_dirty = false;
        self.last_applied_crop_stage = apply_crop_stage;
    }

    pub fn commit_change(&mut self, before: EditParams) {
        self.history.push(before);
        self.preview_dirty = true;
    }
}

impl PhotacApp {
    pub(crate) fn draw_editor_top_bar(&mut self, ctx: &egui::Context, palette: &Palette) {
        let screen = ctx.content_rect();
        let bar_w = screen.width().max(360.0);

        let mut action_save_overwrite = false;
        let mut action_save_copy = false;
        let mut action_save_as = false;
        let mut action_copy_clipboard = false;
        let mut action_reset_all = false;
        let mut action_cancel = false;
        let mut action_toggle_theme = false;
        let mut action_open_resize = false;
        let mut save_btn_rect = Rect::NOTHING;

        Area::new(Id::new("photac_editor_top_bar"))
            .fixed_pos(pos2(0.0, 0.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let resp = Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(8, 5))
                    .shadow(Shadow::NONE)
                    .show(ui, |ui| {
                        ui.set_width(bar_w - 16.0);
                        ui.set_height(28.0);
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.horizontal_centered(|ui| {
                            let (logo_rect, _) =
                                ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                            paint_icon(
                                ui.painter(),
                                logo_rect,
                                IconKind::CatLogo,
                                palette.text_primary,
                                palette.accent_primary,
                            );
                            rect_segment(
                                ui,
                                "EDIT",
                                FontId::monospace(11.0),
                                palette.surface_elevated,
                                Some(palette.accent_primary),
                                palette.accent_primary,
                                44.0,
                                22.0,
                                6.0,
                            );
                            if let Some(path) = self.folder.current_path() {
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                ui.label(
                                    RichText::new(name)
                                        .size(13.0)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                            }

                            toolbar_separator(ui, palette);

                            if let Some(ref mut session) = self.edit_session {
                                let can_undo = session.history.can_undo();
                                let can_redo = session.history.can_redo();

                                ui.add_enabled_ui(can_undo, |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Undo,
                                        "Undo (Ctrl+Z)",
                                        false,
                                        palette,
                                    )
                                    .clicked()
                                        && session.history.undo(&mut session.params)
                                    {
                                        session.preview_dirty = true;
                                    }
                                });
                                ui.add_enabled_ui(can_redo, |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Redo,
                                        "Redo (Ctrl+Y)",
                                        false,
                                        palette,
                                    )
                                    .clicked()
                                        && session.history.redo(&mut session.params)
                                    {
                                        session.preview_dirty = true;
                                    }
                                });

                                let cmp_resp = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Compare (\\)").size(12.0).color(
                                                if session.comparing_original {
                                                    palette.text_on_strong
                                                } else {
                                                    palette.text_primary
                                                },
                                            ),
                                        )
                                        .fill(if session.comparing_original {
                                            palette.border_strong
                                        } else {
                                            palette.surface_elevated
                                        })
                                        .stroke(Stroke::new(1.0_f32, palette.border))
                                        .corner_radius(CornerRadius::same(2))
                                        .min_size(vec2(92.0, 26.0)),
                                    )
                                    .on_hover_text("Hold button or '\\' key to preview original");
                                if cmp_resp.is_pointer_button_down_on() {
                                    session.comparing_original = true;
                                }
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let theme_icon = if self.config.dark_mode {
                                    IconKind::Sun
                                } else {
                                    IconKind::Moon
                                };
                                if icon_button(
                                    ui,
                                    theme_icon,
                                    "Toggle Light / Cozy Dark Theme",
                                    false,
                                    palette,
                                )
                                .clicked()
                                {
                                    action_toggle_theme = true;
                                }

                                if icon_button(
                                    ui,
                                    IconKind::Resize,
                                    "Resize Image (Ctrl+R)",
                                    self.resize_dialog.open,
                                    palette,
                                )
                                .clicked()
                                {
                                    action_open_resize = true;
                                }

                                if let Some(ref mut session) = self.edit_session {
                                    let save_btn = egui::Button::new(
                                        RichText::new("  Save    ")
                                            .size(12.5)
                                            .strong()
                                            .color(palette.text_on_strong),
                                    )
                                    .fill(palette.border_strong)
                                    .stroke(Stroke::new(1.0_f32, palette.border_strong))
                                    .corner_radius(CornerRadius::same(2))
                                    .min_size(vec2(84.0, 26.0));
                                    let resp = ui.add(save_btn);
                                    save_btn_rect = resp.rect;

                                    let cx = resp.rect.right() - 16.0;
                                    let cy = resp.rect.center().y;
                                    let chev_stroke = Stroke::new(1.8_f32, palette.text_on_strong);
                                    ui.painter().line_segment(
                                        [pos2(cx - 3.5, cy - 1.5), pos2(cx, cy + 2.5)],
                                        chev_stroke,
                                    );
                                    ui.painter().line_segment(
                                        [pos2(cx, cy + 2.5), pos2(cx + 3.5, cy - 1.5)],
                                        chev_stroke,
                                    );
                                    if resp.clicked() {
                                        session.save_menu_open = !session.save_menu_open;
                                    }

                                    let cancel_btn = egui::Button::new(
                                        RichText::new("Cancel")
                                            .size(12.5)
                                            .color(palette.text_primary),
                                    )
                                    .fill(palette.surface_elevated)
                                    .stroke(Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(CornerRadius::same(2))
                                    .min_size(vec2(64.0, 26.0));
                                    if ui.add(cancel_btn).clicked() {
                                        action_cancel = true;
                                    }
                                }
                            });
                        });
                    });
                let bar_rect = resp.response.rect;
                ui.painter().line_segment(
                    [
                        pos2(bar_rect.left(), bar_rect.bottom() - 0.5),
                        pos2(bar_rect.right(), bar_rect.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
            });

        // Floating Save ▾ dropdown popup
        if let Some(ref mut session) = self.edit_session {
            if session.save_menu_open && save_btn_rect != Rect::NOTHING {
                let menu_pos = pos2(save_btn_rect.right() - 180.0, 38.0);
                let mut close_menu = false;
                Area::new(Id::new("photac_save_dropdown"))
                    .fixed_pos(menu_pos)
                    .order(Order::Tooltip)
                    .fade_in(false)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(palette.surface)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(Margin::same(4))
                            .shadow(Shadow::NONE)
                            .show(ui, |ui| {
                                ui.set_width(168.0);
                                let menu_item = |ui: &mut Ui, label: &str, accent: bool| -> bool {
                                    let col = if accent {
                                        palette.accent_secondary
                                    } else {
                                        palette.text_primary
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(label).size(13.0).color(col),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(vec2(168.0, 28.0));
                                    ui.add(btn).clicked()
                                };

                                if menu_item(ui, "Copy to clipboard  (Ctrl+C)", false) {
                                    action_copy_clipboard = true;
                                    close_menu = true;
                                }
                                if menu_item(ui, "Save (overwrite)", false) {
                                    action_save_overwrite = true;
                                    close_menu = true;
                                }
                                if menu_item(ui, "Save a copy", false) {
                                    action_save_copy = true;
                                    close_menu = true;
                                }
                                if menu_item(ui, "Save as...  (Ctrl+Shift+S)", false) {
                                    action_save_as = true;
                                    close_menu = true;
                                }
                                ui.separator();
                                if menu_item(ui, "Reset all edits", true) {
                                    action_reset_all = true;
                                    close_menu = true;
                                }
                                if menu_item(ui, "Cancel", false) {
                                    action_cancel = true;
                                    close_menu = true;
                                }
                            });
                    });

                if ctx.input(|i| i.pointer.any_pressed()) {
                    if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                        let menu_rect = Rect::from_min_size(menu_pos, vec2(180.0, 215.0));
                        if !menu_rect.contains(pos) && !save_btn_rect.contains(pos) {
                            close_menu = true;
                        }
                    }
                }
                if close_menu {
                    session.save_menu_open = false;
                }
            }
        }

        if action_toggle_theme {
            self.toggle_theme(ctx);
        }
        if action_open_resize {
            self.open_resize_dialog();
        }
        if action_copy_clipboard {
            self.copy_edited_to_clipboard();
        }
        if action_save_overwrite {
            self.save_edit_overwrite(ctx);
        } else if action_save_copy {
            self.save_edit_copy(ctx);
        } else if action_save_as {
            self.save_as_dialog(ctx);
        } else if action_reset_all {
            if let Some(ref mut session) = self.edit_session {
                let before = session.params.clone();
                session.params = EditParams::default();
                session.commit_change(before);
            }
            self.show_toast("All edits reset", false);
        } else if action_cancel {
            self.exit_edit_mode();
            self.update_window_title(ctx);
        }
    }

    pub(crate) fn draw_editor_canvas(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        palette: &Palette,
    ) {
        let full_avail = ui.available_rect_before_wrap();
        let canvas_rect = Rect::from_min_max(
            pos2(full_avail.left() + 18.0, full_avail.top() + 64.0),
            pos2(
                (full_avail.right() - EDITOR_SIDEBAR_WIDTH - 28.0).max(full_avail.left() + 200.0),
                full_avail.bottom() - 18.0,
            ),
        );
        self.last_canvas_rect = canvas_rect;

        let Some(ref mut session) = self.edit_session else {
            return;
        };
        session.ensure_preview(ctx);

        let (tex_id, img_w, img_h) = if session.comparing_original {
            let (ow, oh) = session.working_base.dimensions();
            (session.original_tex.id(), ow, oh)
        } else if let Some(ref tex) = session.preview_tex {
            (tex.id(), session.preview_size.0, session.preview_size.1)
        } else {
            return;
        };

        let scale = (canvas_rect.width() / img_w.max(1) as f32)
            .min(canvas_rect.height() / img_h.max(1) as f32)
            .min(1.0);
        let draw_size = vec2(img_w as f32 * scale, img_h as f32 * scale);
        let img_rect = Rect::from_center_size(canvas_rect.center(), draw_size);

        let has_alpha = self
            .current_image
            .as_ref()
            .map(|i| i.has_alpha)
            .unwrap_or(false);
        if has_alpha {
            draw_checkerboard(ui.painter(), img_rect, palette);
        }

        ui.painter().image(
            tex_id,
            img_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        if session.comparing_original {
            let badge_rect = Rect::from_center_size(
                pos2(img_rect.center().x, img_rect.top() + 20.0),
                vec2(94.0, 24.0),
            );
            ui.painter()
                .rect_filled(badge_rect, CornerRadius::same(12), palette.border_strong);
            ui.painter().text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                "ORIGINAL",
                egui::FontId::monospace(11.5),
                palette.text_on_strong,
            );
            return;
        }

        if session.active_tab == EditorTab::Crop {
            interact_and_paint_crop_box(ui, ctx, session, img_rect, img_w, img_h, palette);
        } else if session.active_tab == EditorTab::Markup {
            interact_markup_canvas(ui, ctx, session, img_rect);
        }
    }

    pub(crate) fn draw_editor_sidebar(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some(ref mut session) = self.edit_session else {
            return;
        };

        let screen = ctx.content_rect();
        let top_y = 64.0;
        let sidebar_h = (screen.height() - top_y - 14.0).max(260.0);

        Area::new(Id::new("photac_editor_sidebar"))
            .fixed_pos(pos2(screen.right() - EDITOR_SIDEBAR_WIDTH - 12.0, top_y))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(palette.surface_translucent)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(12))
                    .shadow(Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha(if palette.is_dark { 85 } else { 26 }),
                    })
                    .show(ui, |ui| {
                        let inner_w = EDITOR_SIDEBAR_WIDTH - 24.0;
                        ui.set_width(inner_w);
                        ui.set_height(sidebar_h - 24.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let tab_w = (inner_w - 6.0) / 4.0;
                            for (tab, label) in [
                                (EditorTab::Crop, "Crop"),
                                (EditorTab::Enhance, "Enhance"),
                                (EditorTab::Stylize, "Stylize"),
                                (EditorTab::Markup, "Markup"),
                            ] {
                                let active = session.active_tab == tab;
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(tab_w, 32.0), Sense::click());
                                if resp.hovered() && !active {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(8),
                                        palette.surface_hover,
                                    );
                                }
                                ui.painter().text(
                                    pos2(rect.center().x, rect.center().y - 2.0),
                                    Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(12.5),
                                    if active {
                                        palette.text_primary
                                    } else {
                                        palette.text_muted
                                    },
                                );
                                if active {
                                    ui.painter().line_segment(
                                        [
                                            pos2(rect.left() + 8.0, rect.bottom() - 2.0),
                                            pos2(rect.right() - 8.0, rect.bottom() - 2.0),
                                        ],
                                        Stroke::new(3.0_f32, palette.accent_primary),
                                    );
                                }
                                if resp.clicked() {
                                    session.active_tab = tab;
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);

                        ScrollArea::vertical()
                            .id_salt("editor_sidebar_scroll")
                            .show(ui, |ui| {
                                let w = inner_w - 4.0;
                                ui.set_width(w);
                                ui.spacing_mut().slider_width = w - 8.0;
                                match session.active_tab {
                                    EditorTab::Crop => draw_tab_crop(ui, session, w, palette),
                                    EditorTab::Enhance => draw_tab_enhance(ui, session, w, palette),
                                    EditorTab::Stylize => draw_tab_stylize(ui, session, w, palette),
                                    EditorTab::Markup => draw_tab_markup(ui, session, w, palette),
                                }
                            });
                    });
            });
    }
}

fn interact_and_paint_crop_box(
    ui: &mut Ui,
    ctx: &egui::Context,
    session: &mut EditSession,
    img_rect: Rect,
    img_w: u32,
    img_h: u32,
    palette: &Palette,
) {
    let crop = session.params.crop;
    let crop_rect = Rect::from_min_size(
        pos2(
            img_rect.left() + crop.x * img_rect.width(),
            img_rect.top() + crop.y * img_rect.height(),
        ),
        vec2(crop.w * img_rect.width(), crop.h * img_rect.height()),
    );

    let painter = ui.painter();
    let mask_col = Color32::from_rgba_unmultiplied(0x1C, 0x15, 0x14, 155);

    let masks = [
        Rect::from_min_max(img_rect.min, pos2(img_rect.right(), crop_rect.top())),
        Rect::from_min_max(pos2(img_rect.left(), crop_rect.bottom()), img_rect.max),
        Rect::from_min_max(
            pos2(img_rect.left(), crop_rect.top()),
            pos2(crop_rect.left(), crop_rect.bottom()),
        ),
        Rect::from_min_max(
            pos2(crop_rect.right(), crop_rect.top()),
            pos2(img_rect.right(), crop_rect.bottom()),
        ),
    ];
    for m in masks {
        if m.width() > 0.0 && m.height() > 0.0 {
            painter.rect_filled(m, CornerRadius::ZERO, mask_col);
        }
    }

    let grid_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(125));
    for k in [1.0 / 3.0, 2.0 / 3.0] {
        let x = crop_rect.left() + crop_rect.width() * k;
        let y = crop_rect.top() + crop_rect.height() * k;
        painter.line_segment(
            [pos2(x, crop_rect.top()), pos2(x, crop_rect.bottom())],
            grid_stroke,
        );
        painter.line_segment(
            [pos2(crop_rect.left(), y), pos2(crop_rect.right(), y)],
            grid_stroke,
        );
    }

    painter.rect_stroke(
        crop_rect,
        CornerRadius::ZERO,
        Stroke::new(2.0_f32, Color32::WHITE),
        egui::StrokeKind::Inside,
    );

    let handle_stroke = Stroke::new(3.5_f32, palette.accent_primary);
    let arm = 16.0_f32
        .min(crop_rect.width() * 0.28)
        .min(crop_rect.height() * 0.28);
    for (p, sx, sy) in [
        (crop_rect.left_top(), 1.0, 1.0),
        (crop_rect.right_top(), -1.0, 1.0),
        (crop_rect.left_bottom(), 1.0, -1.0),
        (crop_rect.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([p, pos2(p.x + sx * arm, p.y)], handle_stroke);
        painter.line_segment([p, pos2(p.x, p.y + sy * arm)], handle_stroke);
    }
    let edge_arm = 12.0_f32
        .min(crop_rect.width() * 0.2)
        .min(crop_rect.height() * 0.2);
    painter.line_segment(
        [
            pos2(crop_rect.center().x - edge_arm, crop_rect.top()),
            pos2(crop_rect.center().x + edge_arm, crop_rect.top()),
        ],
        handle_stroke,
    );
    painter.line_segment(
        [
            pos2(crop_rect.center().x - edge_arm, crop_rect.bottom()),
            pos2(crop_rect.center().x + edge_arm, crop_rect.bottom()),
        ],
        handle_stroke,
    );
    painter.line_segment(
        [
            pos2(crop_rect.left(), crop_rect.center().y - edge_arm),
            pos2(crop_rect.left(), crop_rect.center().y + edge_arm),
        ],
        handle_stroke,
    );
    painter.line_segment(
        [
            pos2(crop_rect.right(), crop_rect.center().y - edge_arm),
            pos2(crop_rect.right(), crop_rect.center().y + edge_arm),
        ],
        handle_stroke,
    );

    let resp = ui.allocate_rect(img_rect.expand(14.0), Sense::click_and_drag());
    let hit_radius = 14.0_f32;
    let detect_handle = |p: Pos2| -> Option<CropHandle> {
        if p.distance(crop_rect.left_top()) <= hit_radius {
            Some(CropHandle::TopLeft)
        } else if p.distance(crop_rect.right_top()) <= hit_radius {
            Some(CropHandle::TopRight)
        } else if p.distance(crop_rect.left_bottom()) <= hit_radius {
            Some(CropHandle::BottomLeft)
        } else if p.distance(crop_rect.right_bottom()) <= hit_radius {
            Some(CropHandle::BottomRight)
        } else if (p.y - crop_rect.top()).abs() <= hit_radius
            && p.x >= crop_rect.left()
            && p.x <= crop_rect.right()
        {
            Some(CropHandle::Top)
        } else if (p.y - crop_rect.bottom()).abs() <= hit_radius
            && p.x >= crop_rect.left()
            && p.x <= crop_rect.right()
        {
            Some(CropHandle::Bottom)
        } else if (p.x - crop_rect.left()).abs() <= hit_radius
            && p.y >= crop_rect.top()
            && p.y <= crop_rect.bottom()
        {
            Some(CropHandle::Left)
        } else if (p.x - crop_rect.right()).abs() <= hit_radius
            && p.y >= crop_rect.top()
            && p.y <= crop_rect.bottom()
        {
            Some(CropHandle::Right)
        } else if crop_rect.contains(p) {
            Some(CropHandle::Move)
        } else {
            None
        }
    };

    if let Some(hover) = resp.hover_pos() {
        if let Some(h) = session.dragging_handle.or_else(|| detect_handle(hover)) {
            let icon = match h {
                CropHandle::TopLeft | CropHandle::BottomRight => CursorIcon::ResizeNwSe,
                CropHandle::TopRight | CropHandle::BottomLeft => CursorIcon::ResizeNeSw,
                CropHandle::Top | CropHandle::Bottom => CursorIcon::ResizeVertical,
                CropHandle::Left | CropHandle::Right => CursorIcon::ResizeHorizontal,
                CropHandle::Move => CursorIcon::Move,
            };
            ctx.set_cursor_icon(icon);
        }
    }

    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if let Some(h) = detect_handle(pos) {
                session.dragging_handle = Some(h);
                session.drag_start_crop = session.params.crop;
                session.drag_start_pointer = pos;
                session.slider_drag_snapshot = Some(session.params.clone());
            }
        }
    }

    if resp.dragged() {
        if let (Some(handle), Some(pos)) = (session.dragging_handle, resp.interact_pointer_pos()) {
            let dx = (pos.x - session.drag_start_pointer.x) / img_rect.width().max(1.0);
            let dy = (pos.y - session.drag_start_pointer.y) / img_rect.height().max(1.0);
            let start = session.drag_start_crop;
            let locked_ratio = session.params.aspect_preset.ratio(img_w, img_h);
            let img_ratio = img_w.max(1) as f32 / img_h.max(1) as f32;
            let norm_ratio = locked_ratio.map(|r| r / img_ratio);
            const MIN_D: f32 = 0.05;

            if handle == CropHandle::Move {
                session.params.crop = CropRect {
                    x: (start.x + dx).clamp(0.0, 1.0 - start.w),
                    y: (start.y + dy).clamp(0.0, 1.0 - start.h),
                    w: start.w,
                    h: start.h,
                };
            } else {
                let mut l = start.x;
                let mut t = start.y;
                let mut r = start.right();
                let mut b = start.bottom();

                match handle {
                    CropHandle::TopLeft => {
                        l = (start.x + dx).clamp(0.0, r - MIN_D);
                        t = (start.y + dy).clamp(0.0, b - MIN_D);
                    }
                    CropHandle::TopRight => {
                        r = (start.right() + dx).clamp(l + MIN_D, 1.0);
                        t = (start.y + dy).clamp(0.0, b - MIN_D);
                    }
                    CropHandle::BottomLeft => {
                        l = (start.x + dx).clamp(0.0, r - MIN_D);
                        b = (start.bottom() + dy).clamp(t + MIN_D, 1.0);
                    }
                    CropHandle::BottomRight => {
                        r = (start.right() + dx).clamp(l + MIN_D, 1.0);
                        b = (start.bottom() + dy).clamp(t + MIN_D, 1.0);
                    }
                    CropHandle::Left => l = (start.x + dx).clamp(0.0, r - MIN_D),
                    CropHandle::Right => r = (start.right() + dx).clamp(l + MIN_D, 1.0),
                    CropHandle::Top => t = (start.y + dy).clamp(0.0, b - MIN_D),
                    CropHandle::Bottom => b = (start.bottom() + dy).clamp(t + MIN_D, 1.0),
                    CropHandle::Move => {}
                }

                if let Some(nr) = norm_ratio {
                    let mut w = (r - l).max(MIN_D);
                    let mut h = (b - t).max(MIN_D);
                    match handle {
                        CropHandle::Left | CropHandle::Right => {
                            h = (w / nr).clamp(MIN_D, 1.0);
                            w = (h * nr).min(1.0);
                            let cy = (start.y + start.bottom()) * 0.5;
                            t = (cy - h * 0.5).clamp(0.0, 1.0 - h);
                            b = t + h;
                            if handle == CropHandle::Left {
                                l = (r - w).max(0.0);
                            } else {
                                r = (l + w).min(1.0);
                            }
                        }
                        CropHandle::Top | CropHandle::Bottom => {
                            w = (h * nr).clamp(MIN_D, 1.0);
                            h = (w / nr).min(1.0);
                            let cx = (start.x + start.right()) * 0.5;
                            l = (cx - w * 0.5).clamp(0.0, 1.0 - w);
                            r = l + w;
                            if handle == CropHandle::Top {
                                t = (b - h).max(0.0);
                            } else {
                                b = (t + h).min(1.0);
                            }
                        }
                        _ => {
                            if w / h > nr {
                                w = h * nr;
                            } else {
                                h = w / nr;
                            }
                            match handle {
                                CropHandle::TopLeft => {
                                    l = r - w;
                                    t = b - h;
                                }
                                CropHandle::TopRight => {
                                    r = l + w;
                                    t = b - h;
                                }
                                CropHandle::BottomLeft => {
                                    l = r - w;
                                    b = t + h;
                                }
                                CropHandle::BottomRight => {
                                    r = l + w;
                                    b = t + h;
                                }
                                _ => {}
                            }
                        }
                    }
                }

                session.params.crop = CropRect {
                    x: l,
                    y: t,
                    w: r - l,
                    h: b - t,
                }
                .clamped();
            }
        }
    }

    if resp.drag_stopped() {
        session.dragging_handle = None;
        if let Some(before) = session.slider_drag_snapshot.take() {
            if before != session.params {
                session.history.push(before);
            }
        }
    }
}

fn interact_markup_canvas(
    ui: &mut Ui,
    ctx: &egui::Context,
    session: &mut EditSession,
    img_rect: Rect,
) {
    let resp = ui.allocate_rect(img_rect, Sense::click_and_drag());
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::Crosshair);
    }

    let to_norm = |p: Pos2, crop: CropRect| -> [f32; 2] {
        let rx = ((p.x - img_rect.left()) / img_rect.width().max(1.0)).clamp(0.0, 1.0);
        let ry = ((p.y - img_rect.top()) / img_rect.height().max(1.0)).clamp(0.0, 1.0);
        [crop.x + rx * crop.w, crop.y + ry * crop.h]
    };

    if resp.drag_started() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let radius_norm = (session.markup_size / 500.0).clamp(0.003, 0.08);
            let pt = to_norm(pos, session.params.crop);
            session.active_stroke = Some(MarkupStroke {
                tool: session.markup_tool,
                color: session.markup_color,
                radius_norm,
                points: vec![pt],
            });
            session.preview_dirty = true;
        }
    }

    if resp.dragged() {
        if let (Some(pos), Some(ref mut stroke)) =
            (resp.interact_pointer_pos(), session.active_stroke.as_mut())
        {
            let pt = to_norm(pos, session.params.crop);
            let should_add = stroke
                .points
                .last()
                .map(|last| (last[0] - pt[0]).hypot(last[1] - pt[1]) > 0.002)
                .unwrap_or(true);
            if should_add {
                stroke.points.push(pt);
                session.preview_dirty = true;
            }
        }
    }

    if resp.drag_stopped() || (resp.clicked() && !resp.dragged()) {
        if let Some(stroke) = session.active_stroke.take() {
            let before = session.params.clone();
            session.params.strokes.push(stroke);
            session.commit_change(before);
        }
    }
}

fn draw_tab_crop(ui: &mut Ui, session: &mut EditSession, width: f32, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Straighten")
                .size(13.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:+.0}°", session.params.straighten_deg))
                    .size(12.0)
                    .monospace()
                    .color(palette.text_secondary),
            );
        });
    });

    let slider_resp = ui
        .add(
            egui::Slider::new(&mut session.params.straighten_deg, -45.0..=45.0)
                .show_value(false)
                .step_by(0.5),
        )
        .on_hover_text("Double-click to reset to 0°");

    if slider_resp.drag_started() {
        session.slider_drag_snapshot = Some(session.params.clone());
    }
    if slider_resp.changed() {
        session.preview_dirty = true;
    }
    if slider_resp.drag_stopped() {
        if let Some(before) = session.slider_drag_snapshot.take() {
            session.history.push(before);
        }
    }
    if slider_resp.double_clicked() {
        let before = session.params.clone();
        session.params.straighten_deg = 0.0;
        session.commit_change(before);
    }

    let (tick_rect, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let x = tick_rect.left() + 6.0 + t * (tick_rect.width() - 12.0);
        let major = i % 3 == 0;
        let h = if major { 7.0 } else { 4.0 };
        let col = if i == 6 {
            palette.accent_primary
        } else {
            palette.border
        };
        ui.painter().line_segment(
            [pos2(x, tick_rect.top()), pos2(x, tick_rect.top() + h)],
            Stroke::new(if i == 6 { 2.0_f32 } else { 1.0_f32 }, col),
        );
    }

    ui.add_space(8.0);
    section_heading(ui, "Rotate & Flip", palette);
    ui.horizontal(|ui| {
        let btn_w = (width - 18.0) / 4.0;
        for (kind, tip, active, action) in [
            (IconKind::RotateLeft, "Rotate Left 90°", false, 0),
            (IconKind::RotateRight, "Rotate Right 90°", false, 1),
            (IconKind::FlipH, "Flip Horizontal", session.params.flip_h, 2),
            (IconKind::FlipV, "Flip Vertical", session.params.flip_v, 3),
        ] {
            let (rect, resp) = ui.allocate_exact_size(vec2(btn_w, 34.0), Sense::click());
            let bg = if active {
                palette.border_strong
            } else if resp.hovered() {
                palette.surface_hover
            } else {
                palette.surface_elevated
            };
            let fg = if active {
                palette.text_on_strong
            } else {
                palette.text_primary
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(
                    1.0_f32,
                    if resp.hovered() || active {
                        palette.accent_primary
                    } else {
                        palette.border
                    },
                ),
                egui::StrokeKind::Inside,
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), vec2(18.0, 18.0)),
                kind,
                fg,
                palette.accent_primary,
            );
            if resp.on_hover_text(tip).clicked() {
                let before = session.params.clone();
                match action {
                    0 => session.params.rotation = session.params.rotation.rotate_left(),
                    1 => session.params.rotation = session.params.rotation.rotate_right(),
                    2 => session.params.flip_h = !session.params.flip_h,
                    _ => session.params.flip_v = !session.params.flip_v,
                }
                session.commit_change(before);
            }
        }
    });

    ui.add_space(10.0);
    let (pw, ph) = session.preview_size;
    section_heading(ui, "Aspect Ratio", palette);
    draw_aspect_grid(ui, session, AspectPreset::STANDARD, width, pw, ph, palette);

    ui.add_space(10.0);
    section_heading(ui, "Social Media", palette);
    draw_aspect_grid(ui, session, AspectPreset::SOCIAL, width, pw, ph, palette);
}

fn draw_aspect_grid(
    ui: &mut Ui,
    session: &mut EditSession,
    presets: &[AspectPreset],
    width: f32,
    img_w: u32,
    img_h: u32,
    palette: &Palette,
) {
    let cols = 4;
    let gap = 5.0;
    let cell_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;

    for row in presets.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &preset in row {
                let active = session.params.aspect_preset == preset;
                let btn =
                    egui::Button::new(RichText::new(preset.label()).size(11.0).strong().color(
                        if active {
                            palette.text_on_strong
                        } else {
                            palette.text_primary
                        },
                    ))
                    .fill(if active {
                        palette.border_strong
                    } else {
                        palette.surface_elevated
                    })
                    .stroke(Stroke::new(
                        if active { 1.5_f32 } else { 1.0_f32 },
                        if active {
                            palette.accent_primary
                        } else {
                            palette.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .min_size(vec2(cell_w, 28.0));

                if ui.add(btn).on_hover_text(preset.tooltip()).clicked() {
                    let before = session.params.clone();
                    session.params.aspect_preset = preset;
                    if let Some(ratio) = preset.ratio(img_w, img_h) {
                        session.params.crop = CropRect::fit_aspect(ratio, img_w, img_h);
                    } else {
                        session.params.crop = CropRect::full();
                    }
                    session.commit_change(before);
                }
            }
        });
        ui.add_space(4.0);
    }
}

fn draw_tab_enhance(ui: &mut Ui, session: &mut EditSession, width: f32, palette: &Palette) {
    let auto_btn = egui::Button::new(
        RichText::new("Auto Enhance")
            .size(13.0)
            .strong()
            .color(palette.text_on_strong),
    )
    .fill(palette.border_strong)
    .stroke(Stroke::new(1.5_f32, palette.accent_primary))
    .corner_radius(CornerRadius::same(12))
    .min_size(vec2(width, 34.0));
    if ui
        .add(auto_btn)
        .on_hover_text("Automatically balance brightness, contrast, and saturation")
        .clicked()
    {
        let before = session.params.clone();
        session.params.adjustments = compute_auto_enhance(&session.working_base);
        session.commit_change(before);
    }

    ui.add_space(10.0);

    type SliderSpec = (&'static str, f32, f32, fn(&mut Adjustments) -> &mut f32);
    let sliders: [SliderSpec; 8] = [
        ("Brightness", -100.0, 100.0, |a| &mut a.brightness),
        ("Exposure", -100.0, 100.0, |a| &mut a.exposure),
        ("Contrast", -100.0, 100.0, |a| &mut a.contrast),
        ("Highlights", -100.0, 100.0, |a| &mut a.highlights),
        ("Shadows", -100.0, 100.0, |a| &mut a.shadows),
        ("Saturation", -100.0, 100.0, |a| &mut a.saturation),
        ("Warmth", -100.0, 100.0, |a| &mut a.warmth),
        ("Vignette", 0.0, 100.0, |a| &mut a.vignette),
    ];

    for (label, min_v, max_v, getter) in sliders {
        let cur_val = *getter(&mut session.params.adjustments);
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(12.5).color(palette.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{cur_val:.0}"))
                        .size(11.5)
                        .monospace()
                        .color(if cur_val.abs() > 0.5 {
                            palette.accent_secondary
                        } else {
                            palette.text_muted
                        }),
                );
            });
        });

        let before_state = session.params.clone();
        let resp = ui
            .add(
                egui::Slider::new(getter(&mut session.params.adjustments), min_v..=max_v)
                    .show_value(false)
                    .step_by(1.0),
            )
            .on_hover_text("Double-click to reset to 0");

        if resp.drag_started() {
            session.slider_drag_snapshot = Some(before_state);
        }
        if resp.changed() {
            session.preview_dirty = true;
        }
        if resp.drag_stopped() {
            if let Some(before) = session.slider_drag_snapshot.take() {
                session.history.push(before);
            }
        }
        if resp.double_clicked() {
            let before = session.params.clone();
            *getter(&mut session.params.adjustments) = 0.0;
            session.commit_change(before);
        }
        ui.add_space(4.0);
    }

    ui.add_space(8.0);
    let reset_btn = egui::Button::new(
        RichText::new("Reset Adjustments")
            .size(12.5)
            .color(palette.text_primary),
    )
    .fill(palette.surface_elevated)
    .stroke(Stroke::new(1.0_f32, palette.border))
    .corner_radius(CornerRadius::same(10))
    .min_size(vec2(width, 30.0));
    if ui.add(reset_btn).clicked() && !session.params.adjustments.is_identity() {
        let before = session.params.clone();
        session.params.adjustments = Adjustments::default();
        session.commit_change(before);
    }
}

fn draw_tab_stylize(ui: &mut Ui, session: &mut EditSession, width: f32, palette: &Palette) {
    section_heading(ui, "Filter Presets", palette);

    let cols = 3;
    let gap = 7.0;
    let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;

    for row in FilterPreset::ALL.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &preset in row {
                let active = session.params.filter == preset;
                let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 60.0), Sense::click());
                let bg = if active || resp.hovered() {
                    palette.surface_hover
                } else {
                    palette.surface_elevated
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(10),
                    bg,
                    Stroke::new(
                        if active { 2.2_f32 } else { 1.0_f32 },
                        if active {
                            palette.accent_primary
                        } else {
                            palette.border
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                let [sr, sg, sb] = preset.swatch_rgb();
                let swatch_rect = Rect::from_min_max(
                    pos2(rect.left() + 6.0, rect.top() + 6.0),
                    pos2(rect.right() - 6.0, rect.top() + 34.0),
                );
                ui.painter().rect_filled(
                    swatch_rect,
                    CornerRadius::same(6),
                    Color32::from_rgb(sr, sg, sb),
                );
                if active {
                    ui.painter().circle_filled(
                        pos2(swatch_rect.right() - 8.0, swatch_rect.top() + 8.0),
                        4.0,
                        palette.accent_primary,
                    );
                }

                ui.painter().text(
                    pos2(rect.center().x, rect.bottom() - 12.0),
                    Align2::CENTER_CENTER,
                    preset.label(),
                    egui::FontId::proportional(11.5),
                    palette.text_primary,
                );

                if resp.clicked() {
                    let before = session.params.clone();
                    session.params.filter = preset;
                    session.commit_change(before);
                }
            }
        });
        ui.add_space(6.0);
    }

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Intensity")
                .size(12.5)
                .strong()
                .color(palette.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.0}%", session.params.filter_intensity * 100.0))
                    .size(12.0)
                    .monospace()
                    .color(palette.text_secondary),
            );
        });
    });

    let mut pct = session.params.filter_intensity * 100.0;
    let before = session.params.clone();
    let resp = ui.add(
        egui::Slider::new(&mut pct, 0.0..=100.0)
            .show_value(false)
            .step_by(1.0),
    );
    if resp.drag_started() {
        session.slider_drag_snapshot = Some(before);
    }
    if resp.changed() {
        session.params.filter_intensity = (pct / 100.0).clamp(0.0, 1.0);
        session.preview_dirty = true;
    }
    if resp.drag_stopped() {
        if let Some(snap) = session.slider_drag_snapshot.take() {
            session.history.push(snap);
        }
    }
}

fn draw_tab_markup(ui: &mut Ui, session: &mut EditSession, width: f32, palette: &Palette) {
    section_heading(ui, "Drawing Tool", palette);
    ui.horizontal(|ui| {
        let btn_w = (width - 8.0) * 0.5;
        for (tool, label) in [
            (MarkupTool::Pen, "Pen"),
            (MarkupTool::Highlighter, "Highlighter"),
        ] {
            let active = session.markup_tool == tool;
            let btn =
                egui::Button::new(RichText::new(label).size(12.5).strong().color(if active {
                    palette.text_on_strong
                } else {
                    palette.text_primary
                }))
                .fill(if active {
                    palette.border_strong
                } else {
                    palette.surface_elevated
                })
                .stroke(Stroke::new(
                    if active { 1.5_f32 } else { 1.0_f32 },
                    if active {
                        palette.accent_primary
                    } else {
                        palette.border
                    },
                ))
                .corner_radius(CornerRadius::same(10))
                .min_size(vec2(btn_w, 34.0));
            if ui.add(btn).clicked() {
                session.markup_tool = tool;
            }
        }
    });

    ui.add_space(12.0);
    section_heading(ui, "Color", palette);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for &(name, rgb) in MARKUP_SWATCHES {
            let active = session.markup_color == rgb;
            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            ui.painter().circle_filled(
                rect.center(),
                12.0,
                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            );
            ui.painter().circle_stroke(
                rect.center(),
                if active { 14.0 } else { 12.0 },
                Stroke::new(
                    if active { 2.5_f32 } else { 1.0_f32 },
                    if active {
                        palette.accent_primary
                    } else {
                        palette.border
                    },
                ),
            );
            if resp.on_hover_text(name).clicked() {
                session.markup_color = rgb;
            }
        }
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Brush Size")
                .size(12.5)
                .strong()
                .color(palette.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.0} px", session.markup_size))
                    .size(11.5)
                    .monospace()
                    .color(palette.text_secondary),
            );
        });
    });
    ui.add(
        egui::Slider::new(&mut session.markup_size, 2.0..=32.0)
            .show_value(false)
            .step_by(1.0),
    );

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let btn_w = (width - 8.0) * 0.5;
        let undo_btn = egui::Button::new(
            RichText::new("Undo (Ctrl+Z)")
                .size(12.0)
                .color(palette.text_primary),
        )
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(10))
        .min_size(vec2(btn_w, 32.0));
        if ui
            .add_enabled(session.history.can_undo(), undo_btn)
            .clicked()
            && session.history.undo(&mut session.params)
        {
            session.preview_dirty = true;
        }

        let clear_btn = egui::Button::new(
            RichText::new("Clear all")
                .size(12.0)
                .color(palette.accent_secondary),
        )
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(10))
        .min_size(vec2(btn_w, 32.0));
        if ui
            .add_enabled(!session.params.strokes.is_empty(), clear_btn)
            .clicked()
        {
            let before = session.params.clone();
            session.params.strokes.clear();
            session.commit_change(before);
        }
    });

    ui.add_space(10.0);
    ui.label(
        RichText::new("Draw directly on the photo canvas with your mouse.")
            .size(11.5)
            .color(palette.text_muted),
    );
}
