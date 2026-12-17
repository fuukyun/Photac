# Photac — Visual Design & Theme Specification

**Photac** is a lightweight, native Windows Photo Viewer replacement written in pure Rust (`eframe` / `egui`), crafted for cat lovers with a warm, sunlit cozy aesthetic.

---

## 1. Visual Mood & Atmosphere

- **Warm Sunlit Glow**: Built around a sunlit cream canvas (`#FFEED6`), warm cocoa ink (`#643F3A`), golden honey accents (`#FCC529`), and autumn persimmon highlights (`#CF4500`).
- **Tactile & Cozy, Never Cluttered**: Soft rounded geometry (`8px`–`24px` radii, `999px` pill controls), crisp warm borders (`#DCCFCB`), and subtle offset honey accents (`#FCC529`).
- **Photo-First Hero Canvas**: The viewed photo always dominates the viewport. Floating top/bottom HUD chrome auto-hides after inactivity (or can be toggled/pinned with `H`) so the image remains completely unobstructed.
- **Subtle Cat-Lover Craft**:
  - Custom vector-drawn cat-ear and paw iconography rendered natively with `egui::Painter` (no external icon fonts or image dependencies needed).
  - Charming cat-silhouette empty state & drag-and-drop landing screen ("Drop photos here, meow!" with sleeping/perked cat ears motif).
  - Subtle paw-print active indicator in the filmstrip and cozy status pills.

---

## 2. Design Tokens

Light Mode uses a warm cream, cocoa, honey, and persimmon palette. Dark Mode is derived by inverting the cocoa/cream luminance while preserving the exact warm hue family and golden honey / persimmon accents.

### 2.1 Color Palette

| Semantic Role | Light Mode (Warm Sunlit) | Dark Mode (Cozy Espresso) | Usage |
| :--- | :--- | :--- | :--- |
| **Canvas Background** | `#FFEED6` | `#1C1514` | `body { background-color: #ffeed6 }` — main viewport backdrop |
| **Canvas Alt / Pattern Base** | `#F8E6CA` | `#241B19` | `--opening-bg-base: #f8e6ca` — subtle checkerboard / dropzone fill |
| **Surface / Chrome HUD** | `#FFFBEB` | `#2B201E` | Warm butter-cream floating toolbar, filmstrip & EXIF panel |
| **Surface Elevated / Card** | `#FFFFFF` | `#362825` | Crisp card surfaces, input fields, active pill contrast |
| **Surface Hover** | `#FFEFCF` | `#43322E` | Modal backdrop `#ffefcf` — hover state for icon buttons |
| **Primary Accent (Honey Sun)** | `#FCC529` | `#FCC529` | Signature `#fcc529` — active filmstrip frame, focus rings, offset accent shadow, highlights |
| **Secondary Accent (Persimmon)** | `#CF4500` | `#F06A24` | Link & arrow `#cf4500` — primary CTA hover, destructive/warning emphasis, slideshow badge |
| **Tertiary Accent (Sky Glow)** | `#9EDBFD` | `#6EB8E6` | `.white-line` `#9edbfd` — subtle info/GIF badge tint |
| **Text Primary (Cocoa Ink)** | `#643F3A` | `#FFF3E2` | `html { color: #643f3a }` — primary labels, icons, titles (never harsh `#000000`) |
| **Text Secondary** | `#6B4540` | `#DCCFCB` | `--opening-clock-border: #6b4540` — subheadings, metadata keys |
| **Text Muted** | `#A58C86` | `#A58C86` | `--opening-clock-minute-color: #a58c86` — hints, shortcuts, empty state subtext |
| **Border / Divider** | `#DCCFCB` | `#4A3733` | `#dccfcb` — subtle 1px–1.5px outlines on floating chrome & cards |
| **Border Strong / Active** | `#643F3A` | `#FCC529` | Active pill border / inverted button fill (`#643f3a` fill + `#ffffff` text in light mode) |
| **Checkerboard Light / Dark** | `#FFF8EF` / `#F3E2C7` | `#2A201E` / `#221918` | Transparency backdrop behind PNG/WebP/ICO/GIF alpha channels |

### 2.2 Typography Feel

Typography pairs a friendly rounded UI sans with clean monospace for technical details.
- **Native Windows Implementation**: Load Windows' cleanest rounded/friendly system UI font (fallback order: `Segoe UI Variable`, `Yu Gothic UI`, `Segoe UI`) alongside crisp monospace (`Cascadia Mono` / `Consolas` / egui default monospace) for zoom percentages, resolution (`1920 × 1080`), file sizes, and EXIF shutter/ISO values.
- **Hierarchy**:
  - Empty-state headline: `22px` Bold (`#643F3A` / `#FFF3E2`)
  - Panel section titles: `14px` Bold with a `3px` `#FCC529` underline accent (echoing `border-bottom: 6px solid #fcc529`)
  - Body / Filename / Metadata: `13px` Regular/Medium
  - Micro badges / Shortcut hints: `11px` Monospace (`#A58C86`)

### 2.3 Corner Radii & Spacing

Consistent rounded corner radii:
- **Buttons & Thumbnail Cards**: `8px` (`border-radius: 8px`)
- **Floating HUD Bars & EXIF Side Panel**: `16px` (`border-radius: 16px`)
- **Empty-State Drop Card & Dialogs**: `24px` (`border-radius: 24px`)
- **Navigation Arrows, Zoom Pills, Active Tags**: `999px` (full pill / circle)
- **Offset Honey Accent**: `3px–4px` bottom-right `#FCC529` offset highlight on primary buttons and the empty-state drop card (echoing `box-shadow: 4px 4px #fcc529`).

---

## 3. Component & Layout Specifications

### 3.1 Main Viewport (Hero Canvas)
- Occupies 100% of the window area so images bleed edge-to-edge when HUD is hidden.
- Displays a subtle warm checkerboard *only* inside the image bounds when an image has transparency.
- Supports smooth cursor-centered zoom (`10%` to `2000%`), click-and-drag panning when zoomed, 90° left/right rotation, horizontal/vertical flip, and smooth animated GIF playback.
- Double-clicking the canvas toggles Fullscreen (`F11`).

### 3.2 Floating Top Bar (Auto-Hiding)
- Centered/full-width translucent floating pill (`#FFFBEB` @ 94% alpha in Light, `#2B201E` @ 94% alpha in Dark) with `1px` `#DCCFCB` border.
- **Left**: Cat-ear brand emblem + current filename (click or press `F2` to rename inline) + index pill (`3 / 24`).
- **Center**: Quick viewport controls — Zoom Out, Zoom % pill (click to toggle Fit / 100%), Zoom In, Fit (`F`), 1:1 (`1`), Rotate Left/Right, Flip H/V, GIF Play/Pause (shown for animated images).
- **Right**: Slideshow (`F5`), Filmstrip toggle (`T`), Info/EXIF panel (`I`), File Actions menu (Copy, Reveal in Explorer, Set Wallpaper, Recycle Bin), Theme toggle (Sun / Moon), Open File (`Ctrl+O`).

### 3.3 Floating Left / Right Navigation Chevrons
- Soft circular buttons (`40px` diameter) anchored near the left and right edges when hovering near the edges or while HUD is visible.
- Warm `#FFFBEB` fill with `#643F3A` stroke; hover inverts to `#643F3A` fill with `#FFFFFF` stroke.

### 3.4 Toggleable Bottom Thumbnail Filmstrip (`T`)
- Horizontal scrollable strip of square-cropped thumbnails (`64×64px`, `8px` radius) inside a floating rounded tray (`16px` radius).
- Active thumbnail gets a `2.5px` `#FCC529` honey border and a tiny cat-ear silhouette notch on top.
- Auto-scrolls to keep the active image centered.

### 3.5 Toggleable Info / EXIF Side Panel (`I`)
- Right-hand floating card (`290px` wide, `16px` radius) with clean grouped sections:
  - **File**: Name, Folder path, Format, Dimensions, Megapixels, File size, Modified date.
  - **Camera & EXIF** (when available): Camera Make/Model, Lens, Focal Length, Aperture (`f/`), Shutter Speed, ISO, Date Taken, Exposure Bias.
  - **Quick Actions**: Copy Image, Reveal in Explorer, Set as Wallpaper, Move to Recycle Bin.

### 3.6 Cat-Lover Empty State
- Centered warm card (`24px` radius, `2px` `#FCC529` border + subtle `4px 4px` honey offset shadow) with a custom-drawn minimalist cozy cat illustration (ears, whiskers, sleepy eyes, little paw).
- Clear action button ("Open Photo" / `Ctrl+O`) and drag-and-drop prompt ("Drop an image or folder anywhere").
- Subtle toast notifications in the bottom-center for actions like "Copied to clipboard", "Moved to Recycle Bin", "Wallpaper updated", or "Slideshow started (3s)".
