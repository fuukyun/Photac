use egui::{pos2, vec2, Color32, Mesh, Pos2, Rect, TextureId, Vec2};
use std::time::Duration;

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn rotate_right(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg90,
            Self::Deg90 => Self::Deg180,
            Self::Deg180 => Self::Deg270,
            Self::Deg270 => Self::Deg0,
        }
    }

    pub fn rotate_left(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg270,
            Self::Deg90 => Self::Deg0,
            Self::Deg180 => Self::Deg90,
            Self::Deg270 => Self::Deg180,
        }
    }

    pub fn swaps_axes(self) -> bool {
        matches!(self, Self::Deg90 | Self::Deg270)
    }

    pub fn degrees(self) -> u16 {
        match self {
            Self::Deg0 => 0,
            Self::Deg90 => 90,
            Self::Deg180 => 180,
            Self::Deg270 => 270,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ViewportState {
    pub zoom: f32,
    pub fit_mode: bool,
    pub pan: Vec2,
    pub rotation: Rotation,
    pub flip_h: bool,
    pub flip_v: bool,
    pub anim_playing: bool,
    pub anim_frame: usize,
    pub anim_elapsed: Duration,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            fit_mode: true,
            pan: Vec2::ZERO,
            rotation: Rotation::Deg0,
            flip_h: false,
            flip_v: false,
            anim_playing: true,
            anim_frame: 0,
            anim_elapsed: Duration::ZERO,
        }
    }
}

impl ViewportState {
    pub fn reset_for_new_image(&mut self) {
        self.zoom = 1.0;
        self.fit_mode = true;
        self.pan = Vec2::ZERO;
        self.rotation = Rotation::Deg0;
        self.flip_h = false;
        self.flip_v = false;
        self.anim_playing = true;
        self.anim_frame = 0;
        self.anim_elapsed = Duration::ZERO;
    }

    pub fn effective_image_size(&self, raw_w: u32, raw_h: u32) -> Vec2 {
        if self.rotation.swaps_axes() {
            vec2(raw_h as f32, raw_w as f32)
        } else {
            vec2(raw_w as f32, raw_h as f32)
        }
    }

    pub fn compute_fit_zoom(&self, canvas_size: Vec2, raw_w: u32, raw_h: u32) -> f32 {
        let img = self.effective_image_size(raw_w, raw_h);
        if img.x <= 0.0 || img.y <= 0.0 || canvas_size.x <= 1.0 || canvas_size.y <= 1.0 {
            return 1.0;
        }
        let pad = 16.0;
        let avail_w = (canvas_size.x - pad).max(1.0);
        let avail_h = (canvas_size.y - pad).max(1.0);
        let scale = (avail_w / img.x).min(avail_h / img.y);
        // Do not upscale tiny icons past 100% by default unless user zooms manually,
        // wait: Windows Photo Viewer fits up to 100% for small images or scales down large ones.
        scale.clamp(MIN_ZOOM, 1.0)
    }

    pub fn current_zoom(&self, canvas_size: Vec2, raw_w: u32, raw_h: u32) -> f32 {
        if self.fit_mode {
            self.compute_fit_zoom(canvas_size, raw_w, raw_h)
        } else {
            self.zoom
        }
    }

    pub fn set_fit(&mut self) {
        self.fit_mode = true;
        self.pan = Vec2::ZERO;
    }

    pub fn set_actual_size(&mut self) {
        self.fit_mode = false;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    /// Zooms smoothly around `anchor` (e.g. mouse cursor position) in screen space.
    pub fn zoom_at_point(
        &mut self,
        anchor: Pos2,
        canvas_rect: Rect,
        raw_w: u32,
        raw_h: u32,
        factor: f32,
    ) {
        let old_zoom = self.current_zoom(canvas_rect.size(), raw_w, raw_h);
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() < 1e-5 {
            return;
        }

        let center = canvas_rect.center();
        let old_img_center = center + self.pan;
        let offset_from_img_center = anchor - old_img_center;
        let ratio = new_zoom / old_zoom;
        let new_img_center = anchor - offset_from_img_center * ratio;

        self.fit_mode = false;
        self.zoom = new_zoom;
        self.pan = new_img_center - center;
        self.clamp_pan(canvas_rect.size(), raw_w, raw_h);
    }

    pub fn zoom_centered(&mut self, canvas_rect: Rect, raw_w: u32, raw_h: u32, factor: f32) {
        self.zoom_at_point(canvas_rect.center(), canvas_rect, raw_w, raw_h, factor);
    }

    pub fn pan_by(&mut self, delta: Vec2, canvas_size: Vec2, raw_w: u32, raw_h: u32) {
        if self.fit_mode {
            return;
        }
        self.pan += delta;
        self.clamp_pan(canvas_size, raw_w, raw_h);
    }

    pub fn clamp_pan(&mut self, canvas_size: Vec2, raw_w: u32, raw_h: u32) {
        let zoom = self.current_zoom(canvas_size, raw_w, raw_h);
        let drawn = self.effective_image_size(raw_w, raw_h) * zoom;
        let max_x = ((drawn.x - canvas_size.x) * 0.5 + 48.0).max(0.0);
        let max_y = ((drawn.y - canvas_size.y) * 0.5 + 48.0).max(0.0);
        self.pan.x = self.pan.x.clamp(-max_x, max_x);
        self.pan.y = self.pan.y.clamp(-max_y, max_y);
    }

    pub fn can_pan(&self, canvas_size: Vec2, raw_w: u32, raw_h: u32) -> bool {
        if self.fit_mode {
            return false;
        }
        let drawn = self.effective_image_size(raw_w, raw_h) * self.zoom;
        drawn.x > canvas_size.x || drawn.y > canvas_size.y
    }

    pub fn rotate_left(&mut self) {
        self.rotation = self.rotation.rotate_left();
        if self.fit_mode {
            self.pan = Vec2::ZERO;
        }
    }

    pub fn rotate_right(&mut self) {
        self.rotation = self.rotation.rotate_right();
        if self.fit_mode {
            self.pan = Vec2::ZERO;
        }
    }

    pub fn flip_horizontal(&mut self) {
        self.flip_h = !self.flip_h;
    }

    pub fn flip_vertical(&mut self) {
        self.flip_v = !self.flip_v;
    }

    pub fn image_screen_rect(&self, canvas_rect: Rect, raw_w: u32, raw_h: u32) -> Rect {
        let zoom = self.current_zoom(canvas_rect.size(), raw_w, raw_h);
        let drawn = self.effective_image_size(raw_w, raw_h) * zoom;
        let center = canvas_rect.center() + if self.fit_mode { Vec2::ZERO } else { self.pan };
        Rect::from_center_size(center, drawn)
    }

    /// Computes UV coordinates for `[top-left, top-right, bottom-right, bottom-left]`
    /// accounting for rotation and horizontal/vertical flip.
    pub fn transformed_uvs(&self) -> [Pos2; 4] {
        // Base UVs for TL, TR, BR, BL
        let mut uvs = [
            pos2(0.0, 0.0),
            pos2(1.0, 0.0),
            pos2(1.0, 1.0),
            pos2(0.0, 1.0),
        ];

        // Apply rotation (clockwise visual rotation = counter-clockwise UV shift)
        let shift = match self.rotation {
            Rotation::Deg0 => 0,
            Rotation::Deg90 => 3,
            Rotation::Deg180 => 2,
            Rotation::Deg270 => 1,
        };
        uvs.rotate_left(shift);

        // Apply screen-space flips
        if self.flip_h {
            uvs.swap(0, 1);
            uvs.swap(3, 2);
        }
        if self.flip_v {
            uvs.swap(0, 3);
            uvs.swap(1, 2);
        }

        uvs
    }

    pub fn build_image_mesh(&self, rect: Rect, texture_id: TextureId) -> Mesh {
        let uvs = self.transformed_uvs();
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        let mut mesh = Mesh::with_texture(texture_id);
        for i in 0..4 {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: corners[i],
                uv: uvs[i],
                color: Color32::WHITE,
            });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        mesh
    }

    /// Advances animated GIF frame timing; returns remaining time until next frame if playing.
    pub fn advance_animation(
        &mut self,
        dt: Duration,
        frame_delays: &[Duration],
    ) -> Option<Duration> {
        if frame_delays.len() <= 1 || !self.anim_playing {
            return None;
        }
        self.anim_frame %= frame_delays.len();
        self.anim_elapsed += dt;

        let mut safety = 0;
        while safety < frame_delays.len() {
            let delay = frame_delays[self.anim_frame].max(Duration::from_millis(16));
            if self.anim_elapsed >= delay {
                self.anim_elapsed -= delay;
                self.anim_frame = (self.anim_frame + 1) % frame_delays.len();
                safety += 1;
            } else {
                return Some(delay - self.anim_elapsed);
            }
        }
        Some(Duration::from_millis(50))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fit_zoom_and_rotation_swaps_axes() {
        let mut vp = ViewportState::default();
        assert_eq!(vp.effective_image_size(1920, 1080), vec2(1920.0, 1080.0));
        vp.rotate_right();
        assert_eq!(vp.rotation, Rotation::Deg90);
        assert_eq!(vp.effective_image_size(1920, 1080), vec2(1080.0, 1920.0));
        vp.rotate_left();
        assert_eq!(vp.rotation, Rotation::Deg0);

        let fit = vp.compute_fit_zoom(vec2(1016.0, 556.0), 2000, 1000);
        assert!((fit - 0.5).abs() < 1e-4);

        // Small image should not upscale beyond 1.0 in fit mode
        let small_fit = vp.compute_fit_zoom(vec2(1000.0, 800.0), 100, 100);
        assert!((small_fit - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_zoom_at_cursor_preserves_anchor_point() {
        let mut vp = ViewportState::default();
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 800.0));
        let anchor = pos2(700.0, 300.0);

        let before_rect = vp.image_screen_rect(canvas, 2000, 1600);
        let rel_before = (anchor - before_rect.min) / before_rect.size();

        vp.zoom_at_point(anchor, canvas, 2000, 1600, 2.0);
        let after_rect = vp.image_screen_rect(canvas, 2000, 1600);
        let rel_after = (anchor - after_rect.min) / after_rect.size();

        assert!((rel_before.x - rel_after.x).abs() < 1e-3);
        assert!((rel_before.y - rel_after.y).abs() < 1e-3);
    }

    #[test]
    fn test_animation_frame_advance() {
        let mut vp = ViewportState::default();
        let delays = [Duration::from_millis(100), Duration::from_millis(200)];

        let rem = vp.advance_animation(Duration::from_millis(60), &delays);
        assert_eq!(vp.anim_frame, 0);
        assert_eq!(rem, Some(Duration::from_millis(40)));

        let rem = vp.advance_animation(Duration::from_millis(50), &delays);
        assert_eq!(vp.anim_frame, 1);
        assert_eq!(rem, Some(Duration::from_millis(190)));

        vp.anim_playing = false;
        assert_eq!(
            vp.advance_animation(Duration::from_millis(500), &delays),
            None
        );
        assert_eq!(vp.anim_frame, 1);
    }
}
