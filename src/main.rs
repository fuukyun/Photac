#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod d3d11_backend;
mod editor;
mod icons;
mod loader;
mod metadata;
mod platform;
mod theme;
mod ui;
mod updater;
mod viewport;

use app::PhotacApp;
use config::AppConfig;
use d3d11_backend::WindowConfig;
use std::path::PathBuf;

fn main() {
    updater::cleanup_stale_update_files();
    let initial_arg = std::env::args_os().nth(1);
    if initial_arg.as_deref() == Some(std::ffi::OsStr::new("--uninstall")) {
        let _ = platform::unregister_photac();
        return;
    }
    let initial_path = initial_arg.map(PathBuf::from);
    let config = AppConfig::load();
    let icon = theme::build_cat_window_icon();

    let win_cfg = WindowConfig {
        title: "Photac — Cozy Photo Viewer".to_owned(),
        width: config.window_width,
        height: config.window_height,
        min_width: 480.0,
        min_height: 360.0,
        pos: config.window_x.zip(config.window_y),
        icon_rgba: icon.rgba,
        icon_size: icon.width,
    };

    d3d11_backend::run(win_cfg, move |ctx| {
        PhotacApp::new(ctx, config, initial_path)
    });
}
