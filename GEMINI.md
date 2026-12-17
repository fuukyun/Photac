# GEMINI.md — Photac Codebase Context

This file gives Gemini and other AI coding agents a fast, accurate map of Photac's architecture, conventions, UI rules, and build constraints.

## 1. Architecture & Tech Stack

- **Language**: Rust (Edition 2021), Windows-native (`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`).
- **UI**: `egui` `0.34` + `egui-winit` `0.34` (`default-features = false`; zero bundled fonts — loads native `segoeui.ttf` / `consola.ttf` from `C:\Windows\Fonts`).
- **Windowing & Rendering**: `winit` `0.30` + custom **Direct3D 11** renderer (`src/d3d11_backend.rs`) using `windows` `0.61`. No `eframe` or `wgpu` overhead.
- **Shaders**: `build.rs` precompiles HLSL (`egui.hlsl`) into DXBC bytecode (`egui_vs.dxbc`, `egui_ps.dxbc`) at build time via Windows SDK `fxc.exe` so no shader compiler DLLs load at runtime.
- **Image Processing**: `image` `0.25` (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO), `kamadak-exif` `0.6`, `arboard` `3` (clipboard), `trash` `5` (Recycle Bin), `rfd` `0.15` (native file dialogs).
- **Config**: `serde` + `serde_json`, stored at `%APPDATA%\Photac\config.json`.

## 2. Directory & Module Map

| File | Responsibility |
| :--- | :--- |
| `build.rs` | Generates embedded `photac.ico` resource and compiles HLSL shaders to DXBC via `fxc.exe`. |
| `src/main.rs` | Parses CLI file path arg, loads `AppConfig`, builds `WindowConfig`, calls `d3d11_backend::run()`. |
| `src/d3d11_backend.rs` | `D3dRenderer` (D3D11 device/swapchain/buffers/textures), `winit` `ApplicationHandler` (`Runner`), and `resolve_window_placement()` multi-monitor validation. |
| `src/app.rs` | `PhotacApp` root state, `D3dApp::ui` frame loop, keyboard shortcuts (`handle_shortcuts`), HUD auto-hide (`should_show_hud`), file operations, and config persistence on `Drop`. |
| `src/config.rs` | `AppConfig` schema (`window_width/height/x/y`, `dark_mode`, `slideshow_interval_secs`, `show_filmstrip`, `show_info_panel`, `hud_pinned`). |
| `src/loader.rs` | `FolderIndex` (Windows natural sort), `ImageLoader` (background worker threads for display decode capped at `MAX_DISPLAY_EDGE = 2048`, preloading, and thumbnails), plus `decode_image_full_res()` for editing/copying/saving. |
| `src/viewport.rs` | `ViewportState` — fit/actual zoom, cursor-anchored zoom, pan clamping, 90° rotation, H/V flip, UV mesh generation, GIF frame advancement. |
| `src/editor.rs` | Non-destructive edit pipeline (`EditParams`, `EditHistory`, `render_edit_pipeline`, crop/straighten, 8 enhance adjustments, 9 filter presets, pen/highlighter markup, Lanczos3 resize). |
| `src/metadata.rs` | File stats + EXIF parsing (`ImageMetadata`, `ExifData`). |
| `src/platform.rs` | Win32 integrations: clipboard copy, Recycle Bin, Reveal in Explorer, Set as Wallpaper, Print Pictures (`ShellExecuteW`), and HKCU Default Photo Viewer registration. |
| `src/theme.rs` | `Palette::light()` / `Palette::dark()`, `apply_theme()` (global `egui::Style`), `configure_fonts()`, and `build_cat_window_icon()`. |
| `src/icons.rs` | `IconKind` vector painter (`paint_icon`) and strictly square `28×28` `icon_button()`. |
| `src/ui/mod.rs` | Shared UI helpers: `centered_galley_pos()` (glyph `mesh_bounds` optical centering), `fixed_tabular_cell()`, `rect_segment()`, `truncate_text_to_width()`, `toolbar_separator()`, `draw_checkerboard()`, `section_heading()`, `kv_row()`. |
| `src/ui/viewer.rs` | Docked top toolbar (3-zone locked layout + `⋯` overflow menu), docked bottom status bar, rectangular edge `<`/`>` nav buttons, docked Info Panel, docked Filmstrip, empty state, toast, drop overlay. |
| `src/ui/editor_ui.rs` | `EditSession`, docked editor top bar + Save dropdown, interactive crop/markup canvas, and 4-tab editor sidebar. |
| `src/ui/resize_modal.rs` | `ResizeDialog` state and flat rectangular Lanczos3 resize modal. |
| `scripts/register-photac.ps1` | PowerShell script to register/unregister Photac in HKCU Default Apps. |

## 3. Key State Flows

1. **Startup & Multi-Monitor Safety**:
   - `main.rs` loads `AppConfig` → `d3d11_backend.rs::Runner::resumed()` queries `event_loop.available_monitors()` and calls `resolve_window_placement()`.
   - If the saved `(window_x, window_y)` is off-screen (e.g., monitor disconnected or minimized `-32000`), it clamps size to fit and centers on the primary monitor.
   - `app.rs` skips saving window geometry when `fullscreen` or `minimized`.
2. **Image Loading & Memory Discipline**:
   - Display textures are decoded asynchronously downscaled to `<= 2048px` (`MAX_DISPLAY_EDGE`) so GPU/RAM stays low; pixel buffers live on GPU (`TextureHandle`) while `CurrentImageInfo` keeps only lightweight metadata.
   - Full-resolution decoding (`decode_image_full_res`) runs on demand for Copy, Edit Mode, Resize, and Save As.
3. **Navigation & Viewport**:
   - `FolderIndex` scans the parent directory and sorts naturally. Changing images resets `ViewportState` to fit mode and triggers background preloading of neighbors.
4. **Editing**:
   - Entering Edit Mode (`E`) creates `EditSession` with a `<= 1280px` working buffer (`PREVIEW_MAX_EDGE`) for responsive slider/stroke previews; saving re-runs `render_edit_pipeline` on the full-resolution image.
5. **HUD & Menus**:
   - `should_show_hud()` auto-hides viewer chrome after `HUD_IDLE_HIDE_SECS` (`2.8s`) unless `hud_pinned`, `renaming`, `more_menu_open`, `edit_session.is_some()`, or no image is loaded.

## 4. UI & Design Rules (Mandatory)

- **Utilitarian Rectangular Geometry**: Edge-to-edge docked bars (`CornerRadius::ZERO`, `Shadow::NONE`, solid `palette.surface`, 1px `palette.border` hairlines). Internal controls use `CornerRadius::same(2)` max. **No floating capsules, pill badges, circular buttons, glassmorphism, soft shadows, or decorative glows.**
- **Zero Layout Shift ("No Jitter")**:
  - Top bar uses a locked 3-zone layout: Zone 1 (fixed-width file info with `truncate_text_to_width`), Zone 2 (fixed-offset Zoom & Transform), Zone 3 (right-anchored Edit/Copy/`⋯` + Display/Window).
  - All dynamic numbers (`2 / 29`, `42%`, dimensions, file size, format) MUST use monospace tabular figures inside fixed `min_width` slots (`rect_segment` / `fixed_tabular_cell`).
- **Optical Vertical Centering**:
  - Always set explicit row height (`ui.set_height(28.0)` / `18.0`) with `ui.horizontal_centered(...)` in toolbars and status bars. Never nest raw `Frame::new().show()` directly inside `ui.horizontal` (it top-aligns).
  - Always center monospace text inside fixed controls using `centered_galley_pos()` (`galley.mesh_bounds.center()`), because `Consolas` has large descender space that shifts `galley.size()` upward by 2–3px.
- **Iconography**: Square `28×28` buttons, consistent `1.5px` / `1.2px` stroke weight, quiet hover states (`palette.surface_hover` + 1px border), and `palette.accent_primary` reserved strictly for active indicators.
- **Both Themes**: Every UI change must maintain clean contrast in both `Palette::light()` and `Palette::dark()`.

## 5. Build, Test & Verify Commands

```powershell
cargo test                    # Run all unit tests (fast, debug profile)
cargo check                   # Fast compile check
cargo clippy --all-targets    # Lint check
cargo build --release         # Optimized release build (LTO, stripped; ~50s)
```

## 6. Known Quirks & Constraints

- **Locked `photac.exe` on Windows**: `cargo build --release` will fail with `Access is denied (os error 5)` if `target\release\photac.exe` is currently running. Close the app before building release.
- **Windows SDK `fxc.exe` required**: `build.rs` searches `C:\Program Files (x86)\Windows Kits\10\bin\*\x64\fxc.exe` (or `FXC_PATH` env var). Do not remove precompiled DXBC compilation — it keeps runtime memory minimal by avoiding `d3dcompiler_47.dll`.
- **Single-file release binary**: Keep `Cargo.toml` release settings (`opt-level = 3`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) and avoid pulling heavy dependencies (`eframe`, `wgpu`, bundled fonts).
- **PowerShell 5.1**: On Windows dev machines, avoid `&&` chaining in PowerShell 5.1; use `;` and `$LASTEXITCODE`.
