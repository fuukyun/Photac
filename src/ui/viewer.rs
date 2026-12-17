use crate::app::{PhotacApp, TOAST_DURATION_SECS};
use crate::icons::{icon_button, paint_cozy_cat_mascot, paint_icon, IconKind};
use crate::theme::Palette;
use crate::ui::{
    centered_galley_pos, fixed_tabular_cell, kv_row, rect_segment, section_heading,
    toolbar_separator, truncate_text_to_width,
};
use crate::updater::UpdateState;
use egui::{
    pos2, vec2, Align, Align2, Area, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin,
    Order, Rect, RichText, ScrollArea, Sense, Shadow, Stroke, Ui,
};
use std::time::{Duration, Instant};

impl PhotacApp {
    pub(crate) fn draw_empty_state(&mut self, ui: &mut Ui, ctx: &egui::Context, palette: &Palette) {
        let avail = ui.available_rect_before_wrap();
        let center = avail.center();
        let card_size = vec2(440.0_f32.min(avail.width() - 40.0), 376.0);
        let card_rect = Rect::from_center_size(center, card_size);

        ui.painter().rect(
            card_rect,
            CornerRadius::same(2),
            palette.surface,
            Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );

        paint_cozy_cat_mascot(
            ui.painter(),
            pos2(center.x, card_rect.top() + 86.0),
            1.05,
            palette,
        );

        let content_rect = Rect::from_min_max(
            pos2(card_rect.left() + 28.0, card_rect.top() + 148.0),
            pos2(card_rect.right() - 28.0, card_rect.bottom() - 24.0),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!("Photac  v{}", env!("CARGO_PKG_VERSION")))
                        .size(22.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                if let Some(ref err) = self.load_error {
                    ui.label(
                        RichText::new(err)
                            .size(13.0)
                            .color(palette.accent_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("Drop a photo or folder anywhere, meow!")
                            .size(14.0)
                            .color(palette.text_secondary),
                    );
                }
                ui.add_space(14.0);

                let btn = egui::Button::new(
                    RichText::new("Open Photo  (Ctrl+O)")
                        .size(13.5)
                        .strong()
                        .color(palette.text_on_strong),
                )
                .fill(palette.border_strong)
                .stroke(Stroke::new(1.0_f32, palette.border_strong))
                .corner_radius(CornerRadius::same(2))
                .min_size(vec2(240.0, 34.0));

                if ui.add(btn).clicked() {
                    self.open_file_dialog(ctx);
                }

                ui.add_space(8.0);

                let reg_label = if self.default_viewer_registered {
                    "Default Viewer Registered (Re-register)"
                } else {
                    "Register as Windows Default Photo Viewer"
                };
                let reg_btn = egui::Button::new(
                    RichText::new(reg_label)
                        .size(12.5)
                        .color(palette.text_primary),
                )
                .fill(palette.surface_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(2))
                .min_size(vec2(270.0, 30.0));

                if ui
                    .add(reg_btn)
                    .on_hover_text(
                        "Registers Photac in Windows 'Open with' & Default Apps (no admin required)",
                    )
                    .clicked()
                {
                    self.register_default_viewer();
                }

                ui.add_space(12.0);
                ui.label(
                    RichText::new("PNG • JPG • WebP • GIF • BMP • TIFF • ICO")
                        .size(11.5)
                        .monospace()
                        .color(palette.text_muted),
                );
            });
        });
    }

    pub(crate) fn draw_top_bar(&mut self, ctx: &egui::Context, palette: &Palette) {
        if self.edit_session.is_some() {
            self.draw_editor_top_bar(ctx, palette);
            return;
        }

        let screen = ctx.content_rect();
        let bar_w = screen.width().max(320.0);
        let bar_h = 38.0;
        let left_zone_w = (bar_w - 640.0).clamp(150.0, 248.0);
        let mut more_btn_rect = Rect::NOTHING;

        Area::new(Id::new("photac_top_bar"))
            .fixed_pos(pos2(0.0, 0.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(8, 5))
                    .shadow(Shadow::NONE);

                let resp = frame.show(ui, |ui| {
                    ui.set_width(bar_w - 16.0);
                    ui.set_height(28.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.horizontal_centered(|ui| {
                        // Zone 1: Fixed-width file info container (prevents any horizontal shift)
                        ui.allocate_ui_with_layout(
                            vec2(left_zone_w, 28.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (logo_rect, _) =
                                    ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                                paint_icon(
                                    ui.painter(),
                                    logo_rect,
                                    IconKind::CatLogo,
                                    palette.text_primary,
                                    palette.accent_primary,
                                );

                                if self.renaming {
                                    let edit_w = (left_zone_w - 28.0).max(80.0);
                                    let edit = egui::TextEdit::singleline(&mut self.rename_buffer)
                                        .desired_width(edit_w)
                                        .font(egui::TextStyle::Body);
                                    let resp = ui.add(edit);
                                    if self.rename_focus_requested {
                                        resp.request_focus();
                                        self.rename_focus_requested = false;
                                    }
                                    if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        self.commit_rename(ctx);
                                    }
                                } else if let Some(path) = self.folder.current_path() {
                                    let counter_w = 64.0;
                                    let name_max_w =
                                        (left_zone_w - 20.0 - counter_w - 14.0).max(40.0);
                                    let full_name = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    let name_font = FontId::proportional(13.0);
                                    let display_name = truncate_text_to_width(
                                        ui.painter(),
                                        &full_name,
                                        &name_font,
                                        name_max_w,
                                    );
                                    let (name_rect, name_resp) = ui
                                        .allocate_exact_size(vec2(name_max_w, 24.0), Sense::click());
                                    if ui.is_rect_visible(name_rect) {
                                        let painter = ui.painter();
                                        if name_resp.hovered() {
                                            painter.rect_filled(
                                                name_rect,
                                                CornerRadius::same(2),
                                                palette.surface_hover,
                                            );
                                        }
                                        let galley = painter.layout_no_wrap(
                                            display_name,
                                            name_font,
                                            palette.text_primary,
                                        );
                                        let text_pos = pos2(
                                            name_rect.left() + 2.0,
                                            (name_rect.center().y - galley.size().y * 0.5).round(),
                                        );
                                        painter.galley(text_pos, galley, palette.text_primary);
                                    }
                                    let tip = if full_name.is_empty() {
                                        "Click or press F2 to rename".to_owned()
                                    } else {
                                        format!("{full_name}\nClick or press F2 to rename")
                                    };
                                    if name_resp.on_hover_text(tip).clicked() {
                                        self.start_rename();
                                    }

                                    if let Some(idx) = self.folder.current {
                                        rect_segment(
                                            ui,
                                            &format!("{} / {}", idx + 1, self.folder.len()),
                                            FontId::monospace(11.5),
                                            palette.surface_elevated,
                                            Some(palette.border),
                                            palette.text_secondary,
                                            counter_w,
                                            22.0,
                                            6.0,
                                        );
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("Photac")
                                            .strong()
                                            .size(13.5)
                                            .color(palette.text_primary),
                                    );
                                }
                            },
                        );

                        // Zone 2: Fixed-offset Zoom & Transform tools
                        if let Some(ref img) = self.current_image.clone() {
                            let (w, h) = (img.width, img.height);
                            let zoom_pct =
                                (self
                                    .viewport
                                    .current_zoom(self.last_canvas_rect.size(), w, h)
                                    * 100.0)
                                    .round() as i32;

                            toolbar_separator(ui, palette);

                            if icon_button(
                                ui,
                                IconKind::ZoomOut,
                                "Zoom Out (Ctrl+-)",
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport
                                    .zoom_centered(self.last_canvas_rect, w, h, 0.8);
                            }

                            let (zoom_rect, zoom_resp) =
                                ui.allocate_exact_size(vec2(54.0, 24.0), Sense::click());
                            if ui.is_rect_visible(zoom_rect) {
                                let hovered = zoom_resp.hovered();
                                let bg = if hovered {
                                    palette.surface_hover
                                } else {
                                    palette.surface_elevated
                                };
                                let painter = ui.painter();
                                painter.rect(
                                    zoom_rect,
                                    CornerRadius::same(2),
                                    bg,
                                    Stroke::new(1.0_f32, palette.border),
                                    egui::StrokeKind::Inside,
                                );
                                let galley = painter.layout_no_wrap(
                                    format!("{zoom_pct}%"),
                                    FontId::monospace(11.5),
                                    palette.text_primary,
                                );
                                let text_pos = centered_galley_pos(zoom_rect, &galley);
                                painter.galley(text_pos, galley, palette.text_primary);
                            }
                            if zoom_resp
                                .on_hover_text("Click to toggle Fit / 100%")
                                .clicked()
                            {
                                if self.viewport.fit_mode {
                                    self.viewport.set_actual_size();
                                } else {
                                    self.viewport.set_fit();
                                }
                            }

                            if icon_button(ui, IconKind::ZoomIn, "Zoom In (Ctrl++)", false, palette)
                                .clicked()
                            {
                                self.viewport
                                    .zoom_centered(self.last_canvas_rect, w, h, 1.25);
                            }
                            if icon_button(
                                ui,
                                IconKind::FitWindow,
                                "Fit to Window (F)",
                                self.viewport.fit_mode,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.set_fit();
                            }
                            if icon_button(
                                ui,
                                IconKind::ActualSize,
                                "100% Actual Size (1)",
                                !self.viewport.fit_mode && (self.viewport.zoom - 1.0).abs() < 0.01,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.set_actual_size();
                            }

                            toolbar_separator(ui, palette);

                            if icon_button(
                                ui,
                                IconKind::RotateLeft,
                                "Rotate Left 90° (Ctrl+,)",
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.rotate_left();
                            }
                            if icon_button(
                                ui,
                                IconKind::RotateRight,
                                "Rotate Right 90° (Ctrl+.)",
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.rotate_right();
                            }
                            if icon_button(
                                ui,
                                IconKind::FlipH,
                                "Flip Horizontal",
                                self.viewport.flip_h,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.flip_horizontal();
                            }
                            if icon_button(
                                ui,
                                IconKind::FlipV,
                                "Flip Vertical",
                                self.viewport.flip_v,
                                palette,
                            )
                            .clicked()
                            {
                                self.viewport.flip_vertical();
                            }

                            if img.is_animated() {
                                toolbar_separator(ui, palette);
                                let play_icon = if self.viewport.anim_playing {
                                    IconKind::Pause
                                } else {
                                    IconKind::Play
                                };
                                if icon_button(
                                    ui,
                                    play_icon,
                                    if self.viewport.anim_playing {
                                        "Pause GIF"
                                    } else {
                                        "Play GIF"
                                    },
                                    !self.viewport.anim_playing,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.viewport.anim_playing = !self.viewport.anim_playing;
                                }
                            }
                        }

                        // Right-aligned utilities
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                IconKind::OpenFolder,
                                "Open Photo (Ctrl+O)",
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                self.open_file_dialog(ctx);
                            }

                            let theme_icon = if self.config.dark_mode {
                                IconKind::Sun
                            } else {
                                IconKind::Moon
                            };
                            if icon_button(
                                ui,
                                theme_icon,
                                if self.config.dark_mode {
                                    "Switch to Light Theme"
                                } else {
                                    "Switch to Dark Theme"
                                },
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                self.toggle_theme(ctx);
                            }

                            if icon_button(
                                ui,
                                IconKind::Pin,
                                "Pin / Auto-hide HUD (H)",
                                self.config.hud_pinned,
                                palette,
                            )
                            .clicked()
                            {
                                self.config.hud_pinned = !self.config.hud_pinned;
                                self.config.save();
                            }

                            if icon_button(
                                ui,
                                IconKind::Fullscreen,
                                "Fullscreen (F11)",
                                self.fullscreen,
                                palette,
                            )
                            .clicked()
                            {
                                self.toggle_fullscreen(ctx);
                            }

                            if self.current_image.is_some() {
                                if icon_button(
                                    ui,
                                    IconKind::Info,
                                    "Info & EXIF Panel (I)",
                                    self.config.show_info_panel,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.config.show_info_panel = !self.config.show_info_panel;
                                    self.config.save();
                                }
                                if icon_button(
                                    ui,
                                    IconKind::Filmstrip,
                                    "Thumbnail Filmstrip (T)",
                                    self.config.show_filmstrip,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.config.show_filmstrip = !self.config.show_filmstrip;
                                    self.config.save();
                                }
                                if icon_button(
                                    ui,
                                    IconKind::Slideshow,
                                    "Slideshow (F5)",
                                    self.slideshow_active,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.toggle_slideshow();
                                }
                                toolbar_separator(ui, palette);

                                let more_resp = icon_button(
                                    ui,
                                    IconKind::More,
                                    "More Actions",
                                    self.more_menu_open,
                                    palette,
                                );
                                more_btn_rect = more_resp.rect;
                                if more_resp.clicked() {
                                    self.more_menu_open = !self.more_menu_open;
                                }

                                if icon_button(
                                    ui,
                                    IconKind::Copy,
                                    "Copy Image (Ctrl+C)",
                                    false,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.copy_current_to_clipboard();
                                }

                                if icon_button(
                                    ui,
                                    IconKind::Edit,
                                    "Edit Photo (E)",
                                    false,
                                    palette,
                                )
                                .clicked()
                                {
                                    self.more_menu_open = false;
                                    self.enter_edit_mode(ctx);
                                    self.update_window_title(ctx);
                                }
                            }
                        });
                    });
                });

                // Crisp 1px bottom structural hairline border
                let bar_rect = resp.response.rect;
                ui.painter().line_segment(
                    [
                        pos2(bar_rect.left(), bar_rect.bottom() - 0.5),
                        pos2(bar_rect.right(), bar_rect.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );

                if resp.response.hovered() {
                    self.last_hud_activity = Instant::now();
                }
            });

        // Overflow "More Actions" dropdown menu (flat rectangular, 1px hairline border)
        if self.more_menu_open && self.current_image.is_some() && more_btn_rect != Rect::NOTHING {
            let menu_w = 252.0;
            let menu_x = (more_btn_rect.right() - menu_w)
                .max(4.0)
                .min(screen.right() - menu_w - 4.0);
            let menu_pos = pos2(menu_x, bar_h);
            let mut close_menu = false;
            let mut menu_rect = Rect::NOTHING;

            let mut do_resize = false;
            let mut do_save_as = false;
            let mut do_rename = false;
            let mut do_explorer = false;
            let mut do_wallpaper = false;
            let mut do_print = false;
            let mut do_check_updates = false;
            let mut do_delete = false;

            Area::new(Id::new("photac_more_menu"))
                .fixed_pos(menu_pos)
                .order(Order::Tooltip)
                .fade_in(false)
                .show(ctx, |ui| {
                    let frame_resp = Frame::new()
                        .fill(palette.surface)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(Margin::same(4))
                        .shadow(Shadow::NONE)
                        .show(ui, |ui| {
                            ui.set_width(menu_w - 8.0);
                            let menu_item = |ui: &mut Ui,
                                             icon: IconKind,
                                             label: &str,
                                             shortcut: &str,
                                             destructive: bool|
                             -> bool {
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(menu_w - 8.0, 28.0),
                                    Sense::click(),
                                );
                                if ui.is_rect_visible(rect) {
                                    let hovered = resp.hovered();
                                    let painter = ui.painter();
                                    if hovered {
                                        painter.rect_filled(
                                            rect,
                                            CornerRadius::same(2),
                                            palette.surface_hover,
                                        );
                                    }
                                    let fg = if destructive {
                                        palette.accent_secondary
                                    } else {
                                        palette.text_primary
                                    };
                                    let icon_rect = Rect::from_center_size(
                                        pos2(rect.left() + 16.0, rect.center().y),
                                        vec2(15.0, 15.0),
                                    );
                                    paint_icon(painter, icon_rect, icon, fg, palette.accent_primary);

                                    let lbl_galley = painter.layout_no_wrap(
                                        label.to_owned(),
                                        FontId::proportional(12.5),
                                        fg,
                                    );
                                    let lbl_pos = pos2(
                                        rect.left() + 32.0,
                                        (rect.center().y - lbl_galley.size().y * 0.5 - 1.0).round(),
                                    );
                                    painter.galley(lbl_pos, lbl_galley, fg);

                                    if !shortcut.is_empty() {
                                        let sc_galley = painter.layout_no_wrap(
                                            shortcut.to_owned(),
                                            FontId::monospace(10.5),
                                            palette.text_muted,
                                        );
                                        let sc_bounds = sc_galley.mesh_bounds;
                                        let sc_x = if sc_bounds.is_positive() {
                                            (rect.right() - 8.0 - sc_bounds.right()).round()
                                        } else {
                                            (rect.right() - 8.0 - sc_galley.size().x).round()
                                        };
                                        let sc_y = if sc_bounds.is_positive() {
                                            (rect.center().y - sc_bounds.center().y).round()
                                        } else {
                                            (rect.center().y - sc_galley.size().y * 0.5).round()
                                        };
                                        painter.galley(
                                            pos2(sc_x, sc_y),
                                            sc_galley,
                                            palette.text_muted,
                                        );
                                    }
                                }
                                resp.clicked()
                            };

                            if menu_item(ui, IconKind::Resize, "Resize Image...", "Ctrl+R", false) {
                                do_resize = true;
                                close_menu = true;
                            }
                            if menu_item(
                                ui,
                                IconKind::SaveAs,
                                "Save As / Convert...",
                                "Ctrl+Shift+S",
                                false,
                            ) {
                                do_save_as = true;
                                close_menu = true;
                            }
                            if menu_item(ui, IconKind::Rename, "Rename File", "F2", false) {
                                do_rename = true;
                                close_menu = true;
                            }
                            ui.separator();
                            if menu_item(
                                ui,
                                IconKind::Explorer,
                                "Reveal in Explorer",
                                "Ctrl+Shift+E",
                                false,
                            ) {
                                do_explorer = true;
                                close_menu = true;
                            }
                            if menu_item(ui, IconKind::Wallpaper, "Set as Wallpaper", "", false) {
                                do_wallpaper = true;
                                close_menu = true;
                            }
                            if menu_item(ui, IconKind::Print, "Print Pictures...", "Ctrl+P", false)
                            {
                                do_print = true;
                                close_menu = true;
                            }
                            if menu_item(
                                ui,
                                IconKind::Info,
                                "Check for Updates / Repair",
                                "",
                                false,
                            ) {
                                do_check_updates = true;
                                close_menu = true;
                            }
                            ui.separator();
                            if menu_item(
                                ui,
                                IconKind::Trash,
                                "Move to Recycle Bin",
                                "Del",
                                true,
                            ) {
                                do_delete = true;
                                close_menu = true;
                            }
                        });
                    menu_rect = frame_resp.response.rect;
                    if frame_resp.response.hovered() {
                        self.last_hud_activity = Instant::now();
                    }
                });

            if ctx.input(|i| i.pointer.any_pressed()) {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !menu_rect.contains(pos) && !more_btn_rect.contains(pos) {
                        close_menu = true;
                    }
                }
            }

            if close_menu {
                self.more_menu_open = false;
            }
            if do_resize {
                self.open_resize_dialog();
            }
            if do_save_as {
                self.save_as_dialog(ctx);
            }
            if do_rename {
                self.start_rename();
            }
            if do_explorer {
                self.reveal_current_in_explorer();
            }
            if do_wallpaper {
                self.set_current_as_wallpaper();
            }
            if do_print {
                self.print_current();
            }
            if do_check_updates {
                self.app_menu_open = true;
                self.updater.start_check(ctx.clone());
            }
            if do_delete {
                self.delete_current(ctx);
            }
        }
    }

    pub(crate) fn draw_nav_arrows(&mut self, ctx: &egui::Context, palette: &Palette) {
        if self.folder.len() <= 1 || self.edit_session.is_some() {
            return;
        }
        let screen = ctx.content_rect();
        let right_offset = if self.config.show_info_panel {
            290.0
        } else {
            0.0
        };
        let btn_w = 28.0;
        let btn_h = 64.0;
        let cy = screen.center().y;

        for (is_next, x_pos, kind, tip) in [
            (false, 0.0, IconKind::Prev, "Previous Photo (Left)"),
            (
                true,
                screen.right() - right_offset - btn_w,
                IconKind::Next,
                "Next Photo (Right)",
            ),
        ] {
            Area::new(Id::new(if is_next { "nav_next" } else { "nav_prev" }))
                .fixed_pos(pos2(x_pos, (cy - btn_h * 0.5).round()))
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(vec2(btn_w, btn_h), Sense::click());
                    let hovered = resp.hovered();
                    let bg = if hovered {
                        palette.surface_hover
                    } else {
                        palette.surface
                    };
                    let fg = if hovered {
                        palette.accent_primary
                    } else {
                        palette.text_primary
                    };
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::ZERO, bg);
                    painter.rect_stroke(
                        rect,
                        CornerRadius::ZERO,
                        Stroke::new(1.0_f32, palette.border),
                        egui::StrokeKind::Inside,
                    );
                    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
                    paint_icon(painter, icon_rect, kind, fg, palette.accent_primary);

                    if hovered {
                        self.last_hud_activity = Instant::now();
                    }
                    if resp.on_hover_text(tip).clicked() {
                        if is_next {
                            self.go_next(ctx);
                        } else {
                            self.go_prev(ctx);
                        }
                    }
                });
        }
    }

    pub(crate) fn draw_info_panel(&mut self, ctx: &egui::Context, palette: &Palette) {
        if self.edit_session.is_some() {
            return;
        }
        let Some(ref img) = self.current_image.clone() else {
            return;
        };
        let screen = ctx.content_rect();
        let panel_w = 290.0;
        let top_y = 38.0;
        let bottom_h = if self.config.show_filmstrip {
            80.0
        } else {
            26.0
        };
        let panel_h = (screen.height() - top_y - bottom_h).max(200.0);

        Area::new(Id::new("photac_info_panel"))
            .fixed_pos(pos2(screen.right() - panel_w, top_y))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(12))
                    .shadow(Shadow::NONE);

                let resp = frame.show(ui, |ui| {
                    ui.set_width(panel_w - 24.0);
                    ui.set_min_height(panel_h - 24.0);
                    ui.set_max_height(panel_h - 24.0);

                    ScrollArea::vertical().show(ui, |ui| {
                        section_heading(ui, "Photo Details", palette);
                        let meta = &img.metadata;
                        kv_row(ui, "Name", &meta.filename, palette);
                        kv_row(ui, "Format", &meta.format, palette);
                        kv_row(
                            ui,
                            "Dimensions",
                            &format!(
                                "{} × {} ({:.1} MP)",
                                meta.width,
                                meta.height,
                                meta.megapixels()
                            ),
                            palette,
                        );
                        if meta.frame_count > 1 {
                            kv_row(
                                ui,
                                "Animation",
                                &format!("{} frames", meta.frame_count),
                                palette,
                            );
                        }
                        kv_row(ui, "File Size", &meta.formatted_size(), palette);
                        kv_row(ui, "Modified", &meta.formatted_modified(), palette);
                        kv_row(ui, "Folder", &meta.folder, palette);

                        if let Some(ref exif) = meta.exif {
                            if exif.has_visible_fields() {
                                ui.add_space(10.0);
                                section_heading(ui, "Camera & EXIF", palette);
                                if let Some(ref v) = exif.date_taken {
                                    kv_row(ui, "Date Taken", v, palette);
                                }
                                let camera = match (&exif.camera_make, &exif.camera_model) {
                                    (Some(mk), Some(md))
                                        if md.to_lowercase().contains(&mk.to_lowercase()) =>
                                    {
                                        Some(md.clone())
                                    }
                                    (Some(mk), Some(md)) => Some(format!("{mk} {md}")),
                                    (Some(mk), None) => Some(mk.clone()),
                                    (None, Some(md)) => Some(md.clone()),
                                    (None, None) => None,
                                };
                                if let Some(ref v) = camera {
                                    kv_row(ui, "Camera", v, palette);
                                }
                                if let Some(ref v) = exif.lens_model {
                                    kv_row(ui, "Lens", v, palette);
                                }
                                if let Some(ref v) = exif.focal_length {
                                    kv_row(ui, "Focal Length", v, palette);
                                }
                                if let Some(ref v) = exif.aperture {
                                    kv_row(ui, "Aperture", v, palette);
                                }
                                if let Some(ref v) = exif.shutter_speed {
                                    kv_row(ui, "Shutter", v, palette);
                                }
                                if let Some(ref v) = exif.iso {
                                    kv_row(ui, "ISO", v, palette);
                                }
                                if let Some(ref v) = exif.exposure_bias {
                                    kv_row(ui, "Exposure Bias", v, palette);
                                }
                            }
                        }

                        ui.add_space(10.0);
                        section_heading(ui, "Slideshow", palette);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Interval")
                                    .size(12.0)
                                    .color(palette.text_muted),
                            );
                            let slider = egui::Slider::new(
                                &mut self.config.slideshow_interval_secs,
                                1.0..=30.0,
                            )
                            .step_by(0.5)
                            .suffix("s");
                            if ui.add(slider).changed() {
                                self.config.save();
                            }
                        });
                    });
                });

                let panel_rect = resp.response.rect;
                ui.painter().line_segment(
                    [
                        pos2(panel_rect.left() + 0.5, panel_rect.top()),
                        pos2(panel_rect.left() + 0.5, panel_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );

                if resp.response.hovered() {
                    self.last_hud_activity = Instant::now();
                }
            });
    }

    pub(crate) fn draw_filmstrip(&mut self, ctx: &egui::Context, palette: &Palette) {
        if self.folder.is_empty() || self.edit_session.is_some() {
            return;
        }
        let screen = ctx.content_rect();
        let strip_h = 80.0;
        let strip_w = screen.width().max(240.0);

        Area::new(Id::new("photac_filmstrip"))
            .fixed_pos(pos2(0.0, screen.bottom() - strip_h))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(8, 8))
                    .shadow(Shadow::NONE);

                let resp = frame.show(ui, |ui| {
                    ui.set_width(strip_w - 16.0);
                    ui.set_height(strip_h - 16.0);

                    let mut clicked_idx = None;
                    ScrollArea::horizontal()
                        .id_salt("filmstrip_scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let current_idx = self.folder.current;
                                for (idx, path) in self.folder.files.iter().enumerate() {
                                    let is_active = current_idx == Some(idx);
                                    let (rect, item_resp) =
                                        ui.allocate_exact_size(vec2(64.0, 64.0), Sense::click());

                                    if ui.is_rect_visible(rect) {
                                        if let Some(tex) = self.thumbnails.get(path) {
                                            ui.painter().image(
                                                tex.id(),
                                                rect.shrink(2.0),
                                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                        } else {
                                            self.loader.request_thumbnail(path);
                                            ui.painter().rect_filled(
                                                rect.shrink(2.0),
                                                CornerRadius::same(2),
                                                palette.canvas_alt,
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                rect.shrink(20.0),
                                                IconKind::Paw,
                                                palette.text_muted,
                                                palette.accent_primary,
                                            );
                                        }

                                        let stroke = if is_active {
                                            Stroke::new(2.0_f32, palette.accent_primary)
                                        } else if item_resp.hovered() {
                                            Stroke::new(1.0_f32, palette.text_secondary)
                                        } else {
                                            Stroke::new(1.0_f32, palette.border)
                                        };
                                        ui.painter().rect_stroke(
                                            rect,
                                            CornerRadius::same(2),
                                            stroke,
                                            egui::StrokeKind::Inside,
                                        );
                                    }

                                    let name = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    if item_resp.on_hover_text(name).clicked() {
                                        clicked_idx = Some(idx);
                                    }
                                }
                            });
                        });

                    if let Some(idx) = clicked_idx {
                        if self.folder.jump_to(idx).is_some() {
                            self.load_current_image(ctx);
                        }
                    }
                });

                let strip_rect = resp.response.rect;
                ui.painter().line_segment(
                    [
                        pos2(strip_rect.left(), strip_rect.top() + 0.5),
                        pos2(strip_rect.right(), strip_rect.top() + 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );

                if resp.response.hovered() {
                    self.last_hud_activity = Instant::now();
                }
            });
    }

    pub(crate) fn draw_status_pill(&mut self, ctx: &egui::Context, palette: &Palette) {
        if self.edit_session.is_some() || self.config.show_filmstrip {
            return;
        }
        let screen = ctx.content_rect();
        let bar_w = screen.width().max(320.0);
        let bar_h = 26.0;
        let mut app_btn_rect = Rect::NOTHING;
        let mut trigger_check = false;
        let mut trigger_install: Option<Option<crate::updater::ReleaseInfo>> = None;

        Area::new(Id::new("photac_status_pill"))
            .fixed_pos(pos2(0.0, screen.bottom() - bar_h))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let resp = Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(8, 4))
                    .shadow(Shadow::NONE)
                    .show(ui, |ui| {
                        ui.set_width(bar_w - 16.0);
                        ui.set_height(18.0);
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.horizontal_centered(|ui| {
                            // Left zone: Fixed-width image stats (never shifts when right-side update state changes)
                            let (paw_rect, _) =
                                ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                            paint_icon(
                                ui.painter(),
                                paw_rect,
                                IconKind::Paw,
                                palette.text_muted,
                                palette.accent_primary,
                            );

                            if let Some(ref img) = self.current_image {
                                let zoom_pct = (self.viewport.current_zoom(
                                    self.last_canvas_rect.size(),
                                    img.width,
                                    img.height,
                                ) * 100.0)
                                    .round() as i32;

                                toolbar_separator(ui, palette);

                                fixed_tabular_cell(
                                    ui,
                                    &format!("{} × {}", img.width, img.height),
                                    FontId::monospace(11.5),
                                    palette.text_secondary,
                                    96.0,
                                    18.0,
                                );
                                toolbar_separator(ui, palette);
                                fixed_tabular_cell(
                                    ui,
                                    &img.metadata.formatted_size(),
                                    FontId::monospace(11.5),
                                    palette.text_secondary,
                                    68.0,
                                    18.0,
                                );
                                toolbar_separator(ui, palette);
                                fixed_tabular_cell(
                                    ui,
                                    &img.metadata.format,
                                    FontId::monospace(11.5),
                                    palette.text_secondary,
                                    44.0,
                                    18.0,
                                );
                                toolbar_separator(ui, palette);
                                fixed_tabular_cell(
                                    ui,
                                    &format!("{zoom_pct}%"),
                                    FontId::monospace(11.5),
                                    palette.text_primary,
                                    48.0,
                                    18.0,
                                );

                                if self.viewport.rotation.degrees() != 0 {
                                    toolbar_separator(ui, palette);
                                    fixed_tabular_cell(
                                        ui,
                                        &format!("{}°", self.viewport.rotation.degrees()),
                                        FontId::monospace(11.5),
                                        palette.text_secondary,
                                        36.0,
                                        18.0,
                                    );
                                }
                                if img.is_animated() {
                                    toolbar_separator(ui, palette);
                                    rect_segment(
                                        ui,
                                        &format!(
                                            "GIF {}/{}",
                                            self.viewport.anim_frame + 1,
                                            img.frame_delays.len()
                                        ),
                                        FontId::monospace(11.0),
                                        palette.surface_elevated,
                                        Some(palette.border),
                                        palette.text_primary,
                                        64.0,
                                        18.0,
                                        6.0,
                                    );
                                }
                                if self.slideshow_active {
                                    toolbar_separator(ui, palette);
                                    fixed_tabular_cell(
                                        ui,
                                        &format!(
                                            "Slideshow {:.0}s",
                                            self.config.slideshow_interval_secs
                                        ),
                                        FontId::monospace(11.5),
                                        palette.accent_primary,
                                        96.0,
                                        18.0,
                                    );
                                }
                            }

                            // Right-anchored zone: App version button + inline update status/action
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Always-visible compact app info trigger ("Photac vX.Y.Z")
                                let ver_text = format!("Photac v{}", env!("CARGO_PKG_VERSION"));
                                let ver_font = FontId::monospace(11.0);
                                let ver_galley = ui.painter().layout_no_wrap(
                                    ver_text,
                                    ver_font,
                                    palette.text_secondary,
                                );
                                let ver_w = (ver_galley.size().x + 12.0).ceil().max(88.0);
                                let (ver_rect, ver_resp) =
                                    ui.allocate_exact_size(vec2(ver_w, 18.0), Sense::click());
                                app_btn_rect = ver_rect;
                                if ui.is_rect_visible(ver_rect) {
                                    let active = self.app_menu_open;
                                    let hovered = ver_resp.hovered();
                                    let painter = ui.painter();
                                    if active || hovered {
                                        painter.rect(
                                            ver_rect,
                                            CornerRadius::same(2),
                                            if active {
                                                palette.surface_elevated
                                            } else {
                                                palette.surface_hover
                                            },
                                            Stroke::new(1.0_f32, palette.border),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    let pos = centered_galley_pos(ver_rect, &ver_galley);
                                    painter.galley(pos, ver_galley, palette.text_secondary);
                                }
                                if ver_resp
                                    .on_hover_text("App info, updates & repair")
                                    .clicked()
                                {
                                    self.app_menu_open = !self.app_menu_open;
                                }

                                // Contextual inline update action / progress / retry
                                match &self.updater.state {
                                    UpdateState::UpdateAvailable(info) => {
                                        let rel = info.clone();
                                        let label = format!("Update to {}", rel.tag_name);
                                        let font = FontId::monospace(11.0);
                                        let fg = Color32::from_rgb(0x1C, 0x15, 0x14);
                                        let galley = ui.painter().layout_no_wrap(label, font, fg);
                                        let btn_w = (galley.size().x + 14.0).ceil();
                                        let (btn_rect, btn_resp) = ui
                                            .allocate_exact_size(vec2(btn_w, 18.0), Sense::click());
                                        if ui.is_rect_visible(btn_rect) {
                                            let bg = if btn_resp.hovered() {
                                                palette.accent_primary.gamma_multiply(0.90)
                                            } else {
                                                palette.accent_primary
                                            };
                                            let painter = ui.painter();
                                            painter.rect_filled(
                                                btn_rect,
                                                CornerRadius::same(2),
                                                bg,
                                            );
                                            let pos = centered_galley_pos(btn_rect, &galley);
                                            painter.galley(pos, galley, fg);
                                        }
                                        if btn_resp
                                            .on_hover_text(
                                                "Download, verify SHA-256, update in-place & restart",
                                            )
                                            .clicked()
                                        {
                                            trigger_install = Some(Some(rel));
                                        }
                                    }
                                    UpdateState::Downloading {
                                        downloaded, total, ..
                                    } => {
                                        let pct_str = if let Some(t) = total.filter(|t| *t > 0) {
                                            let pct = ((*downloaded as f64 / t as f64) * 100.0)
                                                .clamp(0.0, 100.0)
                                                .round() as u32;
                                            format!("Downloading {pct:>3}%")
                                        } else {
                                            let mb = *downloaded as f64 / (1024.0 * 1024.0);
                                            format!("Downloading {mb:.1}MB")
                                        };
                                        fixed_tabular_cell(
                                            ui,
                                            &pct_str,
                                            FontId::monospace(11.0),
                                            palette.accent_primary,
                                            116.0,
                                            18.0,
                                        );
                                        let frac = total
                                            .filter(|t| *t > 0)
                                            .map(|t| (*downloaded as f32 / t as f32).clamp(0.0, 1.0))
                                            .unwrap_or(0.0);
                                        let (bar_rect, _) =
                                            ui.allocate_exact_size(vec2(48.0, 4.0), Sense::hover());
                                        ui.painter().rect_filled(
                                            bar_rect,
                                            CornerRadius::ZERO,
                                            palette.surface_elevated,
                                        );
                                        if frac > 0.0 {
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(
                                                    bar_rect.min,
                                                    vec2(bar_rect.width() * frac, bar_rect.height()),
                                                ),
                                                CornerRadius::ZERO,
                                                palette.accent_primary,
                                            );
                                        }
                                    }
                                    UpdateState::Verifying { .. } => {
                                        fixed_tabular_cell(
                                            ui,
                                            "Verifying SHA-256...",
                                            FontId::monospace(11.0),
                                            palette.text_secondary,
                                            128.0,
                                            18.0,
                                        );
                                    }
                                    UpdateState::Applying { .. } => {
                                        fixed_tabular_cell(
                                            ui,
                                            "Restarting to update...",
                                            FontId::monospace(11.0),
                                            palette.accent_primary,
                                            140.0,
                                            18.0,
                                        );
                                    }
                                    UpdateState::Error(err) => {
                                        let err_tip = err.clone();
                                        let (retry_rect, retry_resp) =
                                            ui.allocate_exact_size(vec2(48.0, 18.0), Sense::click());
                                        if ui.is_rect_visible(retry_rect) {
                                            let painter = ui.painter();
                                            painter.rect(
                                                retry_rect,
                                                CornerRadius::same(2),
                                                if retry_resp.hovered() {
                                                    palette.surface_hover
                                                } else {
                                                    palette.surface_elevated
                                                },
                                                Stroke::new(1.0_f32, palette.accent_secondary),
                                                egui::StrokeKind::Inside,
                                            );
                                            let g = painter.layout_no_wrap(
                                                "Retry".to_owned(),
                                                FontId::monospace(10.5),
                                                palette.accent_secondary,
                                            );
                                            let pos = centered_galley_pos(retry_rect, &g);
                                            painter.galley(pos, g, palette.accent_secondary);
                                        }
                                        if retry_resp.on_hover_text(&err_tip).clicked() {
                                            trigger_check = true;
                                        }
                                        let (err_rect, err_resp) =
                                            ui.allocate_exact_size(vec2(92.0, 18.0), Sense::hover());
                                        if ui.is_rect_visible(err_rect) {
                                            let g = ui.painter().layout_no_wrap(
                                                "Update failed".to_owned(),
                                                FontId::monospace(11.0),
                                                palette.accent_secondary,
                                            );
                                            let pos = centered_galley_pos(err_rect, &g);
                                            ui.painter().galley(pos, g, palette.accent_secondary);
                                        }
                                        err_resp.on_hover_text(err_tip);
                                    }
                                    UpdateState::Checking => {
                                        fixed_tabular_cell(
                                            ui,
                                            "Checking...",
                                            FontId::monospace(11.0),
                                            palette.text_muted,
                                            76.0,
                                            18.0,
                                        );
                                    }
                                    UpdateState::Idle | UpdateState::UpToDate { .. } => {}
                                }
                            });
                        });
                    });

                let bar_rect = resp.response.rect;
                ui.painter().line_segment(
                    [
                        pos2(bar_rect.left(), bar_rect.top() + 0.5),
                        pos2(bar_rect.right(), bar_rect.top() + 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );

                if resp.response.hovered() {
                    self.last_hud_activity = Instant::now();
                }
            });

        // App Info & Updates popover anchored above the bottom-right "Photac vX.Y.Z" button
        if self.app_menu_open && app_btn_rect != Rect::NOTHING {
            let pop_w = 248.0;
            let pop_x = (screen.right() - pop_w - 6.0).max(4.0);
            let mut close_pop = false;
            let mut pop_rect = Rect::NOTHING;
            let mut do_register = false;
            let busy = self.updater.is_busy();

            Area::new(Id::new("photac_app_popover"))
                .anchor(
                    Align2::RIGHT_BOTTOM,
                    vec2(-(screen.right() - (pop_x + pop_w)), -(bar_h + 4.0)),
                )
                .order(Order::Tooltip)
                .fade_in(false)
                .show(ctx, |ui| {
                    let frame_resp = Frame::new()
                        .fill(palette.surface)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(Margin::same(10))
                        .shadow(Shadow::NONE)
                        .show(ui, |ui| {
                            let inner_w = pop_w - 20.0;
                            ui.set_width(inner_w);

                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Photac v{}", env!("CARGO_PKG_VERSION")))
                                        .size(13.0)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                            });
                            let repo_url = format!("https://github.com/{}", crate::updater::GITHUB_REPO);
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(format!("github.com/{}", crate::updater::GITHUB_REPO))
                                            .size(11.5)
                                            .monospace()
                                            .color(palette.text_muted),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_text("Open GitHub repository")
                                .clicked()
                            {
                                ctx.open_url(egui::OpenUrl::new_tab(repo_url));
                                close_pop = true;
                            }

                            ui.add_space(4.0);
                            match &self.updater.state {
                                UpdateState::Idle => {}
                                UpdateState::Checking => {
                                    ui.label(
                                        RichText::new("Checking GitHub Releases...")
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                    );
                                }
                                UpdateState::UpToDate { latest_tag } => {
                                    ui.label(
                                        RichText::new(format!("Up to date ({latest_tag})"))
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                    );
                                }
                                UpdateState::UpdateAvailable(info) => {
                                    ui.label(
                                        RichText::new(format!("Update available: {}", info.tag_name))
                                            .size(11.5)
                                            .strong()
                                            .color(palette.accent_primary),
                                    );
                                }
                                UpdateState::Downloading {
                                    tag,
                                    downloaded,
                                    total,
                                } => {
                                    let dl_mb = *downloaded as f64 / (1024.0 * 1024.0);
                                    let txt = if let Some(t) = total {
                                        let tot_mb = *t as f64 / (1024.0 * 1024.0);
                                        format!("Downloading {tag}: {dl_mb:.2} / {tot_mb:.2} MB")
                                    } else {
                                        format!("Downloading {tag}: {dl_mb:.2} MB")
                                    };
                                    ui.label(
                                        RichText::new(txt)
                                            .size(11.0)
                                            .monospace()
                                            .color(palette.text_secondary),
                                    );
                                }
                                UpdateState::Verifying { tag } => {
                                    ui.label(
                                        RichText::new(format!("Verifying SHA-256 ({tag})..."))
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                    );
                                }
                                UpdateState::Applying { tag } => {
                                    ui.label(
                                        RichText::new(format!("Installing {tag} and restarting..."))
                                            .size(11.5)
                                            .color(palette.accent_primary),
                                    );
                                }
                                UpdateState::Error(err) => {
                                    ui.label(
                                        RichText::new(err)
                                            .size(11.5)
                                            .color(palette.accent_secondary),
                                    );
                                }
                            }

                            ui.separator();

                            let available_release = match &self.updater.state {
                                UpdateState::UpdateAvailable(info) => Some(info.clone()),
                                _ => None,
                            };

                            ui.add_enabled_ui(!busy, |ui| {
                                if let Some(rel) = available_release {
                                    let upd_btn = egui::Button::new(
                                        RichText::new(format!("Update to {} & Restart", rel.tag_name))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(0x1C, 0x15, 0x14)),
                                    )
                                    .fill(palette.accent_primary)
                                    .stroke(Stroke::new(1.0_f32, palette.accent_primary))
                                    .corner_radius(CornerRadius::same(2))
                                    .min_size(vec2(inner_w, 26.0));
                                    if ui.add(upd_btn).clicked() {
                                        trigger_install = Some(Some(rel));
                                    }
                                } else {
                                    let chk_btn = egui::Button::new(
                                        RichText::new("Check for Updates")
                                            .size(12.0)
                                            .color(palette.text_primary),
                                    )
                                    .fill(palette.surface_elevated)
                                    .stroke(Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(CornerRadius::same(2))
                                    .min_size(vec2(inner_w, 26.0));
                                    if ui.add(chk_btn).clicked() {
                                        trigger_check = true;
                                    }
                                }

                                ui.add_space(4.0);
                                let repair_btn = egui::Button::new(
                                    RichText::new("Repair / Reinstall")
                                        .size(12.0)
                                        .color(palette.text_primary),
                                )
                                .fill(palette.surface_elevated)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(2))
                                .min_size(vec2(inner_w, 26.0));
                                if ui
                                    .add(repair_btn)
                                    .on_hover_text(
                                        "Force download & verify latest release, overwriting photac.exe in-place (keeps settings)",
                                    )
                                    .clicked()
                                {
                                    trigger_install = Some(None);
                                }

                                ui.add_space(4.0);
                                let reg_label = if self.default_viewer_registered {
                                    "Default Viewer Registered (Re-register)"
                                } else {
                                    "Register as Default Photo Viewer"
                                };
                                let reg_btn = egui::Button::new(
                                    RichText::new(reg_label)
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(2))
                                .min_size(vec2(inner_w, 24.0));
                                if ui.add(reg_btn).clicked() {
                                    do_register = true;
                                    close_pop = true;
                                }
                            });
                        });
                    pop_rect = frame_resp.response.rect;
                    if frame_resp.response.hovered() {
                        self.last_hud_activity = Instant::now();
                    }
                });

            if ctx.input(|i| i.pointer.any_pressed()) {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !pop_rect.contains(pos) && !app_btn_rect.contains(pos) {
                        close_pop = true;
                    }
                }
            }
            if close_pop {
                self.app_menu_open = false;
            }
            if do_register {
                self.register_default_viewer();
            }
        }

        if trigger_check {
            self.updater.start_check(ctx.clone());
        } else if let Some(rel) = trigger_install {
            self.updater.start_install(rel, ctx.clone());
        }
    }

    pub(crate) fn draw_toast(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some(ref toast) = self.toast else {
            return;
        };
        let elapsed = toast.created.elapsed().as_secs_f32();
        if elapsed >= TOAST_DURATION_SECS {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_secs_f32(
            (TOAST_DURATION_SECS - elapsed).max(0.05),
        ));

        let y_off = if self.config.show_filmstrip && self.edit_session.is_none() {
            -90.0
        } else {
            -36.0
        };
        Area::new(Id::new("photac_toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, y_off))
            .order(Order::Tooltip)
            .show(ctx, |ui| {
                let bg = if toast.is_error {
                    palette.accent_secondary
                } else {
                    palette.surface_elevated
                };
                let border = if toast.is_error {
                    palette.accent_secondary
                } else {
                    palette.border
                };
                let fg = if toast.is_error {
                    Color32::WHITE
                } else {
                    palette.text_primary
                };
                Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(12, 5))
                    .shadow(Shadow::NONE)
                    .show(ui, |ui| {
                        ui.label(RichText::new(&toast.message).size(12.0).color(fg));
                    });
            });
    }

    pub(crate) fn draw_drop_overlay(&self, ctx: &egui::Context, palette: &Palette) {
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering_files {
            return;
        }
        let screen = ctx.content_rect();
        let painter =
            ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::new("drop_overlay")));
        painter.rect_filled(
            screen,
            CornerRadius::ZERO,
            palette.canvas_bg.gamma_multiply(0.88),
        );
        let box_rect = screen.shrink(20.0);
        painter.rect_stroke(
            box_rect,
            CornerRadius::ZERO,
            Stroke::new(2.0_f32, palette.accent_primary),
            egui::StrokeKind::Inside,
        );
        painter.text(
            screen.center(),
            Align2::CENTER_CENTER,
            "Drop image or folder to open",
            egui::FontId::proportional(20.0),
            palette.text_primary,
        );
    }
}
