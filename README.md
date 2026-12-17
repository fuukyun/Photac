# Photac

A fast, lightweight, native Windows photo viewer and quick editor written in Rust (`winit` + `egui` + custom Direct3D 11 renderer). Built for instant startup, low RAM usage, and a crisp, distraction-free desktop interface.

<!-- Screenshots -->
> **Screenshots**: *Add viewer, edit mode, and light/dark theme screenshots in `docs/` and link them here.*

## Key Features

- **Wide Format Support**: PNG, JPEG, WebP, BMP, TIFF, ICO, and animated GIF (with Play/Pause).
- **Instant Navigation**: Windows Explorer natural filename sorting (`img2.png` before `img10.png`), asynchronous background decoding, and adjacent image preloading.
- **Smooth Viewport**: Cursor-centered zoom, click-and-drag pan, Fit (`F`), 100% (`1`), GPU-instant 90° rotate (`Ctrl+,` / `Ctrl+.`) and flip H/V, Fullscreen (`F11`), Slideshow (`F5`), and bottom Filmstrip (`T`).
- **Built-in Photo Editor (`E`)**: Non-destructive live preview (`<= 1280px` working buffer, full-resolution export) with 4 tabs:
  - **Crop & Transform**: Rule-of-thirds crop handles, `-45°..+45°` straighten with auto-zoom, rotate/flip, aspect presets.
  - **Enhance**: Auto Enhance + 8 adjustment sliders.
  - **Stylize**: 9 filter presets with intensity control.
  - **Markup**: Pen & Highlighter strokes.
  - Includes Hold-to-Compare (`\`), Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), and Save dropdown (Overwrite, Save Copy, Save As, Clipboard).
- **Windows Native Integration**: CLI launch (`photac.exe <path>`), drag-and-drop files/folders, Lanczos3 Resize (`Ctrl+R`), Save As / Format Convert (`Ctrl+Shift+S`), Print Pictures (`Ctrl+P`), Recycle Bin (`Delete`) with auto-advance, inline rename (`F2`), Clipboard copy (`Ctrl+C`), Reveal in Explorer (`Ctrl+Shift+E`), Set as Wallpaper, and EXIF Info panel (`I`).
- **Multi-Monitor Safe**: Validates saved window coordinates against currently connected displays on startup and recovers gracefully if a previously used monitor was disconnected.
- **Utilitarian Light & Dark Themes**: Crisp edge-to-edge rectangular chrome, fixed-width tabular readouts (zero layout shift), and auto-hiding HUD (`H` to pin).

---

## For End Users

### System Requirements
- Windows 10 or Windows 11 (64-bit)
- Direct3D 11-capable GPU (virtually all Windows 10/11 systems)

### Installation
1. Download the latest `Photac-vX.Y.Z-windows-x64.zip` (or standalone `.exe`) from the [Releases](https://github.com/fuukyun/Photac/releases) page.
2. Extract `photac.exe` to any permanent folder (for example, `C:\Tools\Photac\`).
3. *(Optional)* Set Photac as your default photo viewer (no admin rights needed):
   - Open `photac.exe` and click **Register as Windows Default Photo Viewer** (or click `Photac vX.Y.Z` on the bottom-right status bar → **Register as Default Photo Viewer**).
   - Then open **Windows Settings → Apps → Default apps → Photac** and choose the image formats you want Photac to open.
   - To uninstall later, remove **Photac** from **Control Panel → Programs and Features** (or **Settings → Installed apps**).

### Basic Usage
- **Open photos**: Double-click any associated image, drag and drop an image or folder onto the Photac window, or press `Ctrl+O`.
- **Toolbar**: Organized into fixed sections (File Info, Zoom & View, Transform, Edit/Copy/`⋯` More Actions, and Display/Window controls). Secondary tools (Resize, Save As, Rename, Reveal in Explorer, Wallpaper, Print, Delete) live in the `⋯` menu.
- **Updates & Repair**: Photac silently checks for updates on startup. When a new version is available, click **Update to vX.Y.Z** on the bottom-right status bar (or click `Photac vX.Y.Z` to manually check or run **Repair / Reinstall** without losing settings).

### Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+O` | Open photo |
| `Right` / `Space` | Next photo |
| `Left` / `Backspace` | Previous photo |
| `Home` / `End` | First / Last photo |
| `Mouse Wheel` / `Ctrl++` / `Ctrl+-` | Zoom in / out |
| `F` / `Ctrl+0` | Fit to window |
| `1` | 100% actual size |
| `Ctrl+,` / `Ctrl+.` | Rotate 90° left / right |
| `F11` / Double-click | Toggle Fullscreen (`Esc` to exit) |
| `F5` | Toggle Slideshow |
| `T` | Toggle bottom thumbnail filmstrip |
| `I` | Toggle Info & EXIF side panel |
| `H` | Pin / Auto-hide HUD |
| `F2` | Rename current file inline |
| `Ctrl+C` | Copy image to clipboard |
| `Ctrl+Shift+E` | Reveal in Windows Explorer |
| `E` | Toggle Photo Editor (`1`–`4` switch tabs) |
| `\` (hold) | Compare with original in Edit Mode |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo in Edit Mode |
| `Ctrl+R` | Resize Image modal (Lanczos3) |
| `Ctrl+Shift+S` | Save As / Convert format (PNG, JPEG, WebP, BMP) |
| `Ctrl+P` | Print Pictures (native Windows dialog) |
| `Delete` | Move to Recycle Bin & advance |
| `Esc` | Close active menu / modal / exit Edit or Fullscreen |

---

## For Developers

### Prerequisites
- **Rust** (stable toolchain, edition 2021) via [rustup](https://rustup.rs/)
- **Visual Studio Build Tools** with **Windows 10/11 SDK** (required for MSVC linker and `fxc.exe` HLSL shader compiler used by `build.rs`; you may optionally set `FXC_PATH` if `fxc.exe` is in a custom location)

### Clone, Run & Build

```powershell
git clone <repository-url>
cd Photac

# Run in debug mode
cargo run -- path\to\photo.png

# Build optimized release binary (LTO, stripped, single codegen unit)
cargo build --release
.\target\release\photac.exe path\to\photo.png
```

### Tests & Lints

```powershell
# Run unit tests
cargo test

# Type-check & lint
cargo check
cargo clippy --all-targets

# Format check
cargo fmt --check
```

### Releasing a New Version

Releases are built and published automatically by [`.github/workflows/release.yml`](.github/workflows/release.yml) when a `v*` tag is pushed.

1. Bump `version` in `Cargo.toml` (e.g., `0.1.0` → `0.2.0`) and sync `Cargo.lock`:
   ```powershell
   cargo check
   ```
2. Commit the version bump:
   ```powershell
   git add Cargo.toml Cargo.lock
   git commit -m "chore: release v0.2.0"
   ```
3. Create and push the matching tag:
   ```powershell
   git tag v0.2.0
   git push origin master
   git push origin v0.2.0
   ```

The workflow verifies that the tag matches `Cargo.toml`, runs `cargo test`, compiles `photac.exe` on `windows-latest`, and publishes a GitHub Release with `Photac-<tag>-windows-x64.zip`, standalone `Photac-<tag>-windows-x64.exe`, and `SHA256SUMS.txt`.

---

## Project Structure

```text
Photac/
├── build.rs                 # Generates photac.ico & precompiles HLSL shaders to DXBC via fxc.exe
├── Cargo.toml               # Crate manifest & release profile (LTO, strip, panic=abort)
├── scripts/
│   └── register-photac.ps1  # HKCU Windows Default Apps registration script
└── src/
    ├── main.rs              # Entry point, CLI arg parsing, window config
    ├── d3d11_backend.rs     # Custom Direct3D 11 + winit event loop & multi-monitor placement
    ├── app.rs               # PhotacApp root state, shortcuts, HUD lifecycle, image actions
    ├── config.rs            # Persistent JSON config (%APPDATA%\Photac\config.json)
    ├── loader.rs            # Async image/thumbnail decoder, natural folder sorting
    ├── viewport.rs          # Zoom, pan, rotation, flip, and GIF frame timing math
    ├── editor.rs            # Non-destructive image edit pipeline (crop, enhance, filters, markup)
    ├── metadata.rs          # File & EXIF metadata extraction
    ├── platform.rs          # Windows integrations (Explorer, Wallpaper, Print, Clipboard, Registry)
    ├── theme.rs             # Light/Dark color palettes, native Windows font loading
    ├── icons.rs             # Custom vector icons & square toolbar icon button widget
    └── ui/
        ├── mod.rs           # Shared UI primitives (tabular cells, rect segments, ellipsis truncation)
        ├── viewer.rs        # Docked top bar, overflow menu, status bar, nav strips, filmstrip, info panel
        ├── editor_ui.rs     # Editor top bar, canvas interaction, and 4-tab sidebar
        └── resize_modal.rs  # Lanczos3 resize modal dialog
```

## License

Licensed under the [MIT License](LICENSE).
