use crate::config::AppConfig;
use crate::editor::{
    color_image_to_rgba, make_copy_path, render_edit_pipeline, resize_lanczos3, save_rgba_to_path,
    EditParams, EditorTab,
};
use crate::loader::{
    decode_image_full_res, FolderIndex, ImageLoader, LoadedImage, SUPPORTED_EXTENSIONS,
};
use crate::metadata::ImageMetadata;
use crate::platform;
use crate::theme::{apply_theme, configure_fonts, Palette};
use crate::ui::draw_checkerboard;
use crate::ui::editor_ui::EditSession;
use crate::ui::resize_modal::ResizeDialog;
use crate::updater::{self, Updater};
use crate::viewport::ViewportState;
use egui::{
    vec2, CursorIcon, Frame, Key, Margin, Pos2, Rect, RichText, Sense, TextureHandle,
    TextureOptions, ViewportCommand,
};
use image::RgbaImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub(crate) const HUD_IDLE_HIDE_SECS: f32 = 2.8;
pub(crate) const TOAST_DURATION_SECS: f32 = 2.6;

pub(crate) struct Toast {
    pub message: String,
    pub is_error: bool,
    pub created: Instant,
}

/// Lightweight metadata for the currently displayed image (pixel buffers live on GPU only).
#[derive(Clone)]
pub(crate) struct CurrentImageInfo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    pub metadata: ImageMetadata,
    pub frame_delays: Vec<Duration>,
}

impl CurrentImageInfo {
    pub fn is_animated(&self) -> bool {
        self.frame_delays.len() > 1
    }
}

pub struct PhotacApp {
    pub(crate) config: AppConfig,
    pub(crate) folder: FolderIndex,
    pub(crate) loader: ImageLoader,
    pub(crate) viewport: ViewportState,

    pub(crate) current_image: Option<CurrentImageInfo>,
    pub(crate) current_textures: Vec<TextureHandle>,
    pub(crate) loading_path: Option<PathBuf>,
    pub(crate) load_error: Option<String>,

    pub(crate) thumbnails: HashMap<PathBuf, TextureHandle>,

    pub(crate) fullscreen: bool,
    pub(crate) slideshow_active: bool,
    pub(crate) slideshow_last_tick: Instant,

    pub(crate) renaming: bool,
    pub(crate) rename_buffer: String,
    pub(crate) rename_focus_requested: bool,
    pub(crate) more_menu_open: bool,
    pub(crate) app_menu_open: bool,

    pub(crate) edit_session: Option<EditSession>,
    pub(crate) resize_dialog: ResizeDialog,
    pub(crate) default_viewer_registered: bool,
    pub(crate) updater: Updater,
    pending_open_dialog: Option<mpsc::Receiver<Option<PathBuf>>>,
    pending_save_dialog: Option<(mpsc::Receiver<Option<PathBuf>>, RgbaImage)>,

    pub(crate) last_mouse_pos: Option<Pos2>,
    pub(crate) last_hud_activity: Instant,
    pub(crate) last_frame_time: Instant,
    pub(crate) toast: Option<Toast>,
    pub(crate) last_canvas_rect: Rect,
}

impl PhotacApp {
    pub fn new(ctx: egui::Context, config: AppConfig, initial_path: Option<PathBuf>) -> Self {
        configure_fonts(&ctx);
        apply_theme(&ctx, config.dark_mode);

        let loader = ImageLoader::new(ctx.clone());
        let now = Instant::now();

        let mut app = Self {
            config,
            folder: FolderIndex::default(),
            loader,
            viewport: ViewportState::default(),
            current_image: None,
            current_textures: Vec::new(),
            loading_path: None,
            load_error: None,
            thumbnails: HashMap::new(),
            fullscreen: false,
            slideshow_active: false,
            slideshow_last_tick: now,
            renaming: false,
            rename_buffer: String::new(),
            rename_focus_requested: false,
            more_menu_open: false,
            app_menu_open: false,
            edit_session: None,
            resize_dialog: ResizeDialog::default(),
            default_viewer_registered: platform::is_registered_default_viewer(),
            updater: Updater::default(),
            pending_open_dialog: None,
            pending_save_dialog: None,
            last_mouse_pos: None,
            last_hud_activity: now,
            last_frame_time: now,
            toast: None,
            last_canvas_rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
        };

        if let Some(path) = initial_path {
            app.open_path(&path, &ctx);
        }
        // Silent, non-blocking startup check (once per session)
        app.updater.start_silent_check(ctx);

        app
    }

    pub(crate) fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            created: Instant::now(),
        });
    }

    pub(crate) fn current_full_rgba(&self) -> Option<RgbaImage> {
        let info = self.current_image.as_ref()?;
        let loaded = decode_image_full_res(&info.path).ok()?;
        let frame_idx = self
            .viewport
            .anim_frame
            .min(loaded.frames.len().saturating_sub(1));
        Some(color_image_to_rgba(&loaded.frames[frame_idx].image))
    }

    pub(crate) fn enter_edit_mode(&mut self, ctx: &egui::Context) {
        if self.edit_session.is_some() {
            self.edit_session = None;
            return;
        }
        let Some(full_rgba) = self.current_full_rgba() else {
            return;
        };
        self.slideshow_active = false;
        self.renaming = false;
        let mut session = EditSession::new(&full_rgba, ctx);
        session.params.rotation = self.viewport.rotation;
        session.params.flip_h = self.viewport.flip_h;
        session.params.flip_v = self.viewport.flip_v;
        session.preview_dirty = true;
        self.edit_session = Some(session);
        self.last_hud_activity = Instant::now();
    }

    pub(crate) fn exit_edit_mode(&mut self) {
        self.edit_session = None;
    }

    pub(crate) fn render_full_res_edited(&self) -> Option<RgbaImage> {
        let base = self.current_full_rgba()?;
        if let Some(ref session) = self.edit_session {
            Some(render_edit_pipeline(&base, &session.params, true))
        } else {
            let params = EditParams {
                rotation: self.viewport.rotation,
                flip_h: self.viewport.flip_h,
                flip_v: self.viewport.flip_v,
                ..Default::default()
            };
            if params.is_modified() {
                Some(render_edit_pipeline(&base, &params, true))
            } else {
                Some(base)
            }
        }
    }

    pub(crate) fn copy_edited_to_clipboard(&mut self) {
        let Some(rendered) = self.render_full_res_edited() else {
            return;
        };
        let (w, h) = rendered.dimensions();
        match platform::copy_image_to_clipboard(w as usize, h as usize, rendered.as_raw()) {
            Ok(()) => self.show_toast(format!("Copied to clipboard ({w} × {h})"), false),
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn save_edit_overwrite(&mut self, ctx: &egui::Context) {
        let Some(path) = self.folder.current_path().map(Path::to_path_buf) else {
            return;
        };
        let Some(rendered) = self.render_full_res_edited() else {
            return;
        };
        match save_rgba_to_path(&rendered, &path) {
            Ok(()) => {
                self.loader.evict(&path);
                self.thumbnails.remove(&path);
                self.edit_session = None;
                self.load_current_image(ctx);
                self.show_toast("Saved changes", false);
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn save_edit_copy(&mut self, ctx: &egui::Context) {
        let Some(orig_path) = self.folder.current_path().map(Path::to_path_buf) else {
            return;
        };
        let Some(rendered) = self.render_full_res_edited() else {
            return;
        };
        let copy_path = make_copy_path(&orig_path, "edited");
        match save_rgba_to_path(&rendered, &copy_path) {
            Ok(()) => {
                self.edit_session = None;
                self.open_path(&copy_path, ctx);
                let name = copy_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "copy".to_owned());
                self.show_toast(format!("Saved copy: {name}"), false);
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn save_as_dialog(&mut self, ctx: &egui::Context) {
        if self.pending_save_dialog.is_some() {
            return;
        }
        let Some(rendered) = self.render_full_res_edited() else {
            return;
        };
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save Image As — Photac")
            .add_filter("PNG Image", &["png"])
            .add_filter("JPEG Image", &["jpg", "jpeg"])
            .add_filter("WebP Image", &["webp"])
            .add_filter("BMP Image", &["bmp"]);

        if let Some(cur) = self.folder.current_path() {
            if let Some(parent) = cur.parent() {
                dialog = dialog.set_directory(parent);
            }
            if let Some(stem) = cur.file_stem().and_then(|s| s.to_str()) {
                dialog = dialog.set_file_name(format!("{stem}.png"));
            }
        }

        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.pending_save_dialog = Some((rx, rendered));
        let _ = std::thread::Builder::new()
            .name("photac-save-dialog".into())
            .spawn(move || {
                let picked = dialog.save_file();
                let _ = tx.send(picked);
                ctx_clone.request_repaint();
            });
    }

    pub(crate) fn open_resize_dialog(&mut self) {
        if let Some(ref session) = self.edit_session {
            let (w, h) = if let Some(ref img) = self.current_image {
                let (rw, rh) = if session.params.rotation.swaps_axes() {
                    (img.height, img.width)
                } else {
                    (img.width, img.height)
                };
                let cw = ((session.params.crop.w * rw as f32).round() as u32).max(1);
                let ch = ((session.params.crop.h * rh as f32).round() as u32).max(1);
                (cw, ch)
            } else {
                session.preview_size
            };
            self.resize_dialog.open_for(w, h);
        } else if let Some(ref img) = self.current_image {
            let (w, h) = if self.viewport.rotation.swaps_axes() {
                (img.height, img.width)
            } else {
                (img.width, img.height)
            };
            self.resize_dialog.open_for(w, h);
        }
    }

    pub(crate) fn execute_resize_save(&mut self, ctx: &egui::Context) {
        let Some(orig_path) = self.folder.current_path().map(Path::to_path_buf) else {
            return;
        };
        let Some(source) = self.render_full_res_edited() else {
            return;
        };
        let (nw, nh) = self.resize_dialog.parsed_dims();
        let resized = resize_lanczos3(&source, nw, nh);
        let dest = make_copy_path(&orig_path, &format!("{nw}x{nh}"));
        match save_rgba_to_path(&resized, &dest) {
            Ok(()) => {
                self.resize_dialog.open = false;
                self.edit_session = None;
                self.open_path(&dest, ctx);
                self.show_toast(format!("Saved resized copy ({nw} × {nh})"), false);
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn print_current(&mut self) {
        let Some(path) = self.folder.current_path() else {
            return;
        };
        match platform::print_image(path) {
            Ok(()) => self.show_toast("Opened Windows Print Pictures dialog", false),
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn register_default_viewer(&mut self) {
        match platform::register_as_default_photo_viewer() {
            Ok(()) => {
                self.default_viewer_registered = true;
                self.show_toast(
                    "Registered! You can now pick Photac in Windows Default Apps",
                    false,
                );
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn open_path(&mut self, path: &Path, ctx: &egui::Context) {
        self.renaming = false;
        self.edit_session = None;
        self.resize_dialog.open = false;
        self.folder = FolderIndex::from_path(path);
        self.thumbnails.clear();
        if self.folder.is_empty() {
            self.current_image = None;
            self.current_textures.clear();
            self.loading_path = None;
            self.load_error = Some(format!("No supported images found in {}", path.display()));
            self.update_window_title(ctx);
            return;
        }
        self.load_current_image(ctx);
    }

    pub(crate) fn open_file_dialog(&mut self, ctx: &egui::Context) {
        if self.pending_open_dialog.is_some() {
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .set_title("Open Photo — Photac")
            .add_filter("Images", SUPPORTED_EXTENSIONS);
        if let Some(cur) = self.folder.current_path().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(cur);
        }

        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.pending_open_dialog = Some(rx);
        let _ = std::thread::Builder::new()
            .name("photac-open-dialog".into())
            .spawn(move || {
                let picked = dialog.pick_file();
                let _ = tx.send(picked);
                ctx_clone.request_repaint();
            });
    }

    pub(crate) fn load_current_image(&mut self, ctx: &egui::Context) {
        self.load_error = None;
        self.renaming = false;
        self.edit_session = None;
        self.viewport.reset_for_new_image();

        let Some(path) = self.folder.current_path().map(Path::to_path_buf) else {
            self.current_image = None;
            self.current_textures.clear();
            self.loading_path = None;
            self.update_window_title(ctx);
            return;
        };

        if let Some(cached) = self.loader.get_cached(&path) {
            self.set_loaded_image(cached, ctx);
        } else {
            self.loading_path = Some(path.clone());
            self.loader.request_image(&path, true);
        }

        for neighbor in self.folder.neighbor_paths() {
            self.loader.request_image(&neighbor, false);
        }
        self.update_window_title(ctx);
    }

    fn set_loaded_image(&mut self, img: Arc<LoadedImage>, ctx: &egui::Context) {
        let tex_opts = TextureOptions::LINEAR;
        let mut textures = Vec::with_capacity(img.frames.len());
        let mut frame_delays = Vec::with_capacity(img.frames.len());
        for (i, frame) in img.frames.iter().enumerate() {
            let name = format!("img:{}:{i}", img.path.display());
            let handle = ctx.load_texture(name, frame.image.clone(), tex_opts);
            textures.push(handle);
            frame_delays.push(frame.delay);
        }
        let path = img.path.clone();
        self.current_textures = textures;
        self.current_image = Some(CurrentImageInfo {
            path: img.path.clone(),
            width: img.width,
            height: img.height,
            has_alpha: img.has_alpha,
            metadata: img.metadata.clone(),
            frame_delays,
        });
        // Drop CPU-side RGBA buffer now that textures are uploaded to GPU
        drop(img);
        self.loader.evict(&path);
        self.loading_path = None;
        self.load_error = None;
        self.update_window_title(ctx);
    }

    pub(crate) fn update_window_title(&self, ctx: &egui::Context) {
        let title = if let Some(path) = self.folder.current_path() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Photo".to_owned());
            let pos = self
                .folder
                .current
                .map(|i| format!(" ({}/{})", i + 1, self.folder.len()))
                .unwrap_or_default();
            if self.edit_session.is_some() {
                format!("Editing {name} — Photac")
            } else {
                format!("{name}{pos} — Photac")
            }
        } else {
            "Photac — Cozy Photo Viewer".to_owned()
        };
        ctx.send_viewport_cmd(ViewportCommand::Title(title));
    }

    pub(crate) fn go_next(&mut self, ctx: &egui::Context) {
        if self.folder.next().is_some() {
            self.load_current_image(ctx);
        }
    }

    pub(crate) fn go_prev(&mut self, ctx: &egui::Context) {
        if self.folder.prev().is_some() {
            self.load_current_image(ctx);
        }
    }

    fn go_first(&mut self, ctx: &egui::Context) {
        if self.folder.first().is_some() {
            self.load_current_image(ctx);
        }
    }

    fn go_last(&mut self, ctx: &egui::Context) {
        if self.folder.last().is_some() {
            self.load_current_image(ctx);
        }
    }

    pub(crate) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
    }

    pub(crate) fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.config.dark_mode = !self.config.dark_mode;
        apply_theme(ctx, self.config.dark_mode);
        self.config.save();
    }

    pub(crate) fn toggle_slideshow(&mut self) {
        if self.folder.len() <= 1 {
            self.show_toast("Need at least 2 photos for a slideshow", false);
            return;
        }
        self.slideshow_active = !self.slideshow_active;
        self.slideshow_last_tick = Instant::now();
        if self.slideshow_active {
            self.show_toast(
                format!(
                    "Slideshow started ({:.1}s)",
                    self.config.slideshow_interval_secs
                ),
                false,
            );
        } else {
            self.show_toast("Slideshow paused", false);
        }
    }

    pub(crate) fn copy_current_to_clipboard(&mut self) {
        let Some(rgba) = self.current_full_rgba() else {
            return;
        };
        let (w, h) = rgba.dimensions();
        match platform::copy_image_to_clipboard(w as usize, h as usize, rgba.as_raw()) {
            Ok(()) => self.show_toast("Copied image to clipboard", false),
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn delete_current(&mut self, ctx: &egui::Context) {
        let Some(path) = self.folder.current_path().map(Path::to_path_buf) else {
            return;
        };
        match platform::move_to_recycle_bin(&path) {
            Ok(()) => {
                self.loader.evict(&path);
                self.thumbnails.remove(&path);
                self.folder.remove_current();
                self.load_current_image(ctx);
                self.show_toast("Moved to Recycle Bin", false);
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn reveal_current_in_explorer(&mut self) {
        let Some(path) = self.folder.current_path() else {
            return;
        };
        if let Err(e) = platform::reveal_in_explorer(path) {
            self.show_toast(e, true);
        }
    }

    pub(crate) fn set_current_as_wallpaper(&mut self) {
        let Some(path) = self.folder.current_path() else {
            return;
        };
        match platform::set_as_wallpaper(path) {
            Ok(()) => self.show_toast("Desktop wallpaper updated", false),
            Err(e) => self.show_toast(e, true),
        }
    }

    pub(crate) fn start_rename(&mut self) {
        let Some(path) = self.folder.current_path() else {
            return;
        };
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            self.rename_buffer = name.to_owned();
            self.renaming = true;
            self.rename_focus_requested = true;
            self.last_hud_activity = Instant::now();
        }
    }

    pub(crate) fn commit_rename(&mut self, ctx: &egui::Context) {
        self.renaming = false;
        let new_name = self.rename_buffer.trim();
        if new_name.is_empty() {
            return;
        }
        let Some(old_path) = self.folder.current_path().map(Path::to_path_buf) else {
            return;
        };
        let Some(parent) = old_path.parent() else {
            return;
        };
        let new_path = parent.join(new_name);
        if new_path == old_path {
            return;
        }
        if new_path.exists() {
            self.show_toast("A file with that name already exists", true);
            return;
        }
        match std::fs::rename(&old_path, &new_path) {
            Ok(()) => {
                self.loader.evict(&old_path);
                if let Some(thumb) = self.thumbnails.remove(&old_path) {
                    self.thumbnails.insert(new_path.clone(), thumb);
                }
                self.folder.update_current_path(new_path.clone());
                if let Some(ref mut info) = self.current_image {
                    info.path = new_path.clone();
                    info.metadata.filename = new_name.to_owned();
                    info.metadata.full_path = new_path;
                }
                self.update_window_title(ctx);
                self.show_toast(format!("Renamed to {new_name}"), false);
            }
            Err(e) => self.show_toast(format!("Rename failed: {e}"), true),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.renaming {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.renaming = false;
            }
            return;
        }

        if self.resize_dialog.open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.resize_dialog.open = false;
            }
            return;
        }

        if self.more_menu_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.more_menu_open = false;
            return;
        }

        if self.app_menu_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.app_menu_open = false;
            return;
        }

        let (ctrl, shift) =
            ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));

        // Global shortcuts (View + Edit)
        if ctrl && shift && ctx.input(|i| i.key_pressed(Key::S)) {
            self.save_as_dialog(ctx);
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::R)) && self.current_image.is_some() {
            self.open_resize_dialog();
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::P)) && self.current_image.is_some() {
            self.print_current();
            return;
        }

        // Edit Mode shortcuts
        if let Some(ref mut session) = self.edit_session {
            session.comparing_original = ctx.input(|i| i.key_down(Key::Backslash));

            if ctrl && ctx.input(|i| i.key_pressed(Key::C)) {
                self.copy_edited_to_clipboard();
                return;
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::Z)) {
                if session.history.undo(&mut session.params) {
                    session.preview_dirty = true;
                }
                return;
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::Y)) {
                if session.history.redo(&mut session.params) {
                    session.preview_dirty = true;
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape))
                || (!ctrl && ctx.input(|i| i.key_pressed(Key::E)))
            {
                self.exit_edit_mode();
                self.update_window_title(ctx);
                return;
            }
            if !ctrl {
                if ctx.input(|i| i.key_pressed(Key::Num1)) {
                    session.active_tab = EditorTab::Crop;
                } else if ctx.input(|i| i.key_pressed(Key::Num2)) {
                    session.active_tab = EditorTab::Enhance;
                } else if ctx.input(|i| i.key_pressed(Key::Num3)) {
                    session.active_tab = EditorTab::Stylize;
                } else if ctx.input(|i| i.key_pressed(Key::Num4)) {
                    session.active_tab = EditorTab::Markup;
                }
            }
            return;
        }

        // View Mode shortcuts
        if ctrl && ctx.input(|i| i.key_pressed(Key::O)) {
            self.open_file_dialog(ctx);
            return;
        }
        if ctrl && shift && ctx.input(|i| i.key_pressed(Key::E)) {
            self.reveal_current_in_explorer();
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::C)) {
            self.copy_current_to_clipboard();
            return;
        }
        if !ctrl && ctx.input(|i| i.key_pressed(Key::E)) && self.current_image.is_some() {
            self.enter_edit_mode(ctx);
            self.update_window_title(ctx);
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::F11)) {
            self.toggle_fullscreen(ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.slideshow_active {
                self.slideshow_active = false;
                self.show_toast("Slideshow stopped", false);
            }
        }

        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.toggle_slideshow();
        }
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            self.start_rename();
        }
        if ctx.input(|i| i.key_pressed(Key::Delete)) {
            self.delete_current(ctx);
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::Space)) {
            self.slideshow_last_tick = Instant::now();
            self.go_next(ctx);
        } else if ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::Backspace)) {
            self.slideshow_last_tick = Instant::now();
            self.go_prev(ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Home)) {
            self.go_first(ctx);
        } else if ctx.input(|i| i.key_pressed(Key::End)) {
            self.go_last(ctx);
        }

        if let Some(ref img) = self.current_image {
            let (w, h) = (img.width, img.height);
            if ctx.input(|i| i.key_pressed(Key::F))
                || (ctrl && ctx.input(|i| i.key_pressed(Key::Num0)))
            {
                self.viewport.set_fit();
            } else if !ctrl && ctx.input(|i| i.key_pressed(Key::Num1)) {
                self.viewport.set_actual_size();
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals))
            {
                self.viewport
                    .zoom_centered(self.last_canvas_rect, w, h, 1.25);
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Minus)) {
                self.viewport
                    .zoom_centered(self.last_canvas_rect, w, h, 0.8);
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Comma)) {
                self.viewport.rotate_left();
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Period)) {
                self.viewport.rotate_right();
            }
        }

        if !ctrl {
            if ctx.input(|i| i.key_pressed(Key::I)) {
                self.config.show_info_panel = !self.config.show_info_panel;
                self.config.save();
            } else if ctx.input(|i| i.key_pressed(Key::T)) {
                self.config.show_filmstrip = !self.config.show_filmstrip;
                self.config.save();
            } else if ctx.input(|i| i.key_pressed(Key::H)) {
                self.config.hud_pinned = !self.config.hud_pinned;
                self.config.save();
                self.show_toast(
                    if self.config.hud_pinned {
                        "HUD pinned"
                    } else {
                        "HUD auto-hide enabled"
                    },
                    false,
                );
            }
        }
    }

    fn poll_background_work(&mut self, ctx: &egui::Context) {
        let loaded_items = self.loader.poll_images();
        let current_target = self.folder.current_path().map(Path::to_path_buf);

        for item in loaded_items {
            if current_target.as_ref() == Some(&item.path) {
                match item.result {
                    Ok(img) => self.set_loaded_image(img, ctx),
                    Err(err) => {
                        self.current_image = None;
                        self.current_textures.clear();
                        self.loading_path = None;
                        self.load_error = Some(err);
                    }
                }
            }
        }

        for thumb in self.loader.poll_thumbnails() {
            let name = format!("thumb:{}", thumb.path.display());
            let handle = ctx.load_texture(name, thumb.image, TextureOptions::LINEAR);
            self.thumbnails.insert(thumb.path, handle);
        }

        if let Some(ref rx) = self.pending_open_dialog {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.pending_open_dialog = None;
                    self.open_path(&path, ctx);
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending_open_dialog = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        if let Some((ref rx, _)) = self.pending_save_dialog {
            match rx.try_recv() {
                Ok(Some(dest)) => {
                    let (_, rendered) = self.pending_save_dialog.take().unwrap();
                    match save_rgba_to_path(&rendered, &dest) {
                        Ok(()) => {
                            self.edit_session = None;
                            self.open_path(&dest, ctx);
                            let name = dest
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            self.show_toast(format!("Exported {name}"), false);
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending_save_dialog = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        self.updater.poll();
        if let Some(exe_path) = self.updater.pending_relaunch.take() {
            self.config.save();
            let current_img = self.folder.current_path().map(Path::to_path_buf);
            match updater::relaunch_executable(&exe_path, current_img.as_deref()) {
                Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                Err(e) => {
                    self.updater.state = updater::UpdateState::Error(e.clone());
                    self.show_toast(e, true);
                }
            }
        }
    }

    fn should_show_hud(&self, ctx: &egui::Context) -> bool {
        if self.current_image.is_none()
            || self.renaming
            || self.more_menu_open
            || self.app_menu_open
            || self.updater.is_busy()
            || self.config.hud_pinned
            || self.edit_session.is_some()
        {
            return true;
        }
        let elapsed = self.last_hud_activity.elapsed().as_secs_f32();
        if elapsed < HUD_IDLE_HIDE_SECS {
            let rem = Duration::from_secs_f32((HUD_IDLE_HIDE_SECS - elapsed).max(0.05));
            ctx.request_repaint_after(rem);
            true
        } else {
            false
        }
    }
}

impl Drop for PhotacApp {
    fn drop(&mut self) {
        self.config.save();
    }
}

impl crate::d3d11_backend::D3dApp for PhotacApp {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx_owned = ui.ctx().clone();
        let ctx = &ctx_owned;
        let now = Instant::now();
        let dt = now.saturating_duration_since(self.last_frame_time);
        self.last_frame_time = now;

        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            if self
                .last_mouse_pos
                .map(|p| p.distance(pos) > 3.0)
                .unwrap_or(true)
            {
                self.last_mouse_pos = Some(pos);
                self.last_hud_activity = now;
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first_path) = dropped.first() {
            self.open_path(first_path, ctx);
        }

        self.poll_background_work(ctx);
        self.handle_shortcuts(ctx);

        if self.slideshow_active && self.edit_session.is_none() && self.folder.len() > 1 {
            let interval = Duration::from_secs_f32(self.config.slideshow_interval_secs.max(0.5));
            let elapsed = self.slideshow_last_tick.elapsed();
            if elapsed >= interval {
                self.slideshow_last_tick = now;
                self.go_next(ctx);
            } else {
                ctx.request_repaint_after(interval - elapsed);
            }
        }

        if self.edit_session.is_none() {
            if let Some(ref img) = self.current_image {
                if img.is_animated() {
                    if let Some(rem) = self.viewport.advance_animation(dt, &img.frame_delays) {
                        ctx.request_repaint_after(rem);
                    }
                }
            }
        }

        let palette = Palette::for_mode(self.config.dark_mode);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas_bg)
                    .inner_margin(Margin::ZERO),
            )
            .show_inside(ui, |ui| {
                if self.edit_session.is_some() {
                    self.draw_editor_canvas(ui, ctx, &palette);
                    return;
                }

                let canvas_rect = ui.available_rect_before_wrap();
                self.last_canvas_rect = canvas_rect;

                if let Some(ref img) = self.current_image.clone() {
                    let response = ui.allocate_rect(canvas_rect, Sense::click_and_drag());

                    if response.double_clicked() {
                        self.toggle_fullscreen(ctx);
                    }

                    let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll_y.abs() > 0.1 && response.hovered() {
                        let factor = (1.0 + scroll_y * 0.003).clamp(0.75, 1.35);
                        let anchor = ctx
                            .input(|i| i.pointer.hover_pos())
                            .unwrap_or_else(|| canvas_rect.center());
                        self.viewport.zoom_at_point(
                            anchor,
                            canvas_rect,
                            img.width,
                            img.height,
                            factor,
                        );
                    }

                    let can_pan = self
                        .viewport
                        .can_pan(canvas_rect.size(), img.width, img.height);
                    if response.dragged() && can_pan {
                        self.viewport.pan_by(
                            response.drag_delta(),
                            canvas_rect.size(),
                            img.width,
                            img.height,
                        );
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                    } else if response.hovered() && can_pan {
                        ctx.set_cursor_icon(CursorIcon::Grab);
                    }

                    let img_rect =
                        self.viewport
                            .image_screen_rect(canvas_rect, img.width, img.height);
                    if img.has_alpha {
                        draw_checkerboard(ui.painter(), img_rect, &palette);
                    }

                    let frame_idx = self
                        .viewport
                        .anim_frame
                        .min(self.current_textures.len().saturating_sub(1));
                    if let Some(tex) = self.current_textures.get(frame_idx) {
                        let mesh = self.viewport.build_image_mesh(img_rect, tex.id());
                        ui.painter().add(egui::Shape::mesh(mesh));
                    }
                } else if self.loading_path.is_some() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Loading photo...")
                                .size(15.0)
                                .color(palette.text_secondary),
                        );
                    });
                } else {
                    self.draw_empty_state(ui, ctx, &palette);
                }
            });

        if self.should_show_hud(ctx) {
            self.draw_top_bar(ctx, &palette);
            self.draw_nav_arrows(ctx, &palette);
            self.draw_status_pill(ctx, &palette);
        }

        if self.edit_session.is_some() {
            self.draw_editor_sidebar(ctx, &palette);
        } else {
            if self.config.show_info_panel && self.current_image.is_some() {
                self.draw_info_panel(ctx, &palette);
            }
            if self.config.show_filmstrip && !self.folder.is_empty() {
                self.draw_filmstrip(ctx, &palette);
            }
        }

        self.draw_resize_modal(ctx, &palette);
        self.draw_toast(ctx, &palette);
        self.draw_drop_overlay(ctx, &palette);

        ctx.input(|i| {
            let minimized = i.viewport().minimized.unwrap_or(false);
            if !self.fullscreen && !minimized {
                if let Some(inner) = i.viewport().inner_rect {
                    if inner.width() > 200.0 && inner.height() > 200.0 {
                        self.config.window_width = inner.width();
                        self.config.window_height = inner.height();
                    }
                }
                if let Some(outer) = i.viewport().outer_rect {
                    if outer.min.x.is_finite() && outer.min.y.is_finite() {
                        self.config.window_x = Some(outer.min.x);
                        self.config.window_y = Some(outer.min.y);
                    }
                }
            }
        });
    }
}
