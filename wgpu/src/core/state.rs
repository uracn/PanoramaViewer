pub const DEFAULT_FOV: f32 = 70.0_f32 * std::f32::consts::PI / 180.0;
pub const MIN_FOV: f32 = 12.0_f32 * std::f32::consts::PI / 180.0;
pub const MAX_FOV: f32 = 140.0_f32 * std::f32::consts::PI / 180.0;
pub const DRAG_SENSITIVITY: f32 = 0.0045;
pub const AUTO_ROTATE_STEP: f32 = 0.0025;
/// 普通照片平移范围上限（屏幕像素），仅用于防止数值溢出。
pub const PHOTO_PAN_LIMIT: f32 = 200_000.0;
pub const PHOTO_MIN_ZOOM: f32 = 1.0;
pub const PHOTO_MAX_ZOOM: f32 = 32.0;
pub const PANO_RATIO_MIN: f32 = 1.99;
pub const PANO_RATIO_MAX: f32 = 2.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Panorama,
    Photo,
}

impl ViewMode {
    pub fn for_aspect(width: u32, height: u32) -> Self {
        if height == 0 {
            return Self::Photo;
        }
        let ratio = width as f32 / height as f32;
        if (PANO_RATIO_MIN..=PANO_RATIO_MAX).contains(&ratio) {
            Self::Panorama
        } else {
            Self::Photo
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::Panorama => 0,
            Self::Photo => 1,
        }
    }

    pub fn from_u32(value: u32) -> Self {
        if value == 0 {
            Self::Panorama
        } else {
            Self::Photo
        }
    }
}

#[derive(Debug, Clone)]
pub struct ViewerState {
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub mode: ViewMode,
    pub pan_x: f32,
    pub pan_y: f32,
    pub photo_zoom: f32,
    pub auto_rotate: bool,
    pub dirty: bool,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            fov: DEFAULT_FOV,
            mode: ViewMode::Panorama,
            pan_x: 0.0,
            pan_y: 0.0,
            photo_zoom: PHOTO_MIN_ZOOM,
            auto_rotate: false,
            dirty: true,
        }
    }
}

impl ViewerState {
    pub fn drag_by(&mut self, dx: f32, dy: f32) {
        match self.mode {
            ViewMode::Panorama => {
                self.yaw += dx * DRAG_SENSITIVITY;
                self.pitch = (self.pitch + dy * DRAG_SENSITIVITY)
                    .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
            }
            ViewMode::Photo => {
                self.pan_x = (self.pan_x + dx).clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT);
                self.pan_y = (self.pan_y + dy).clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT);
            }
        }
        self.dirty = true;
    }

    pub fn zoom(&mut self, steps: f32) {
        match self.mode {
            ViewMode::Panorama => {
                self.fov = (self.fov * 0.9_f32.powf(steps)).clamp(MIN_FOV, MAX_FOV);
            }
            ViewMode::Photo => {
                self.photo_zoom = (self.photo_zoom / 0.9_f32.powf(steps))
                    .clamp(PHOTO_MIN_ZOOM, PHOTO_MAX_ZOOM);
            }
        }
        self.dirty = true;
    }

    pub fn zoom_by_ratio(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        match self.mode {
            ViewMode::Panorama => {
                self.fov = (self.fov * ratio).clamp(MIN_FOV, MAX_FOV);
            }
            ViewMode::Photo => {
                self.photo_zoom = (self.photo_zoom / ratio)
                    .clamp(PHOTO_MIN_ZOOM, PHOTO_MAX_ZOOM);
            }
        }
        self.dirty = true;
    }

    pub fn rotate_by(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw += dyaw;
        self.pitch = (self.pitch + dpitch)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        self.dirty = true;
    }

    pub fn toggle_auto_rotate(&mut self) {
        self.auto_rotate = !self.auto_rotate;
        self.dirty = true;
    }

    pub fn reset_view_transform(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.fov = DEFAULT_FOV;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.photo_zoom = PHOTO_MIN_ZOOM;
        self.auto_rotate = false;
        self.dirty = true;
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        if self.mode != mode {
            self.mode = mode;
            self.reset_view_transform();
        }
        self.dirty = true;
    }

    pub fn reset(&mut self) {
        let mode = self.mode;
        *self = Self::default();
        self.mode = mode;
    }

    pub fn tick_auto_rotate(&mut self) {
        if self.auto_rotate && self.mode == ViewMode::Panorama {
            self.yaw -= AUTO_ROTATE_STEP;
            self.dirty = true;
        }
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_selects_panorama_only_near_two() {
        assert_eq!(ViewMode::for_aspect(2000, 1000), ViewMode::Panorama);
        assert_eq!(ViewMode::for_aspect(1990, 1000), ViewMode::Panorama);
        assert_eq!(ViewMode::for_aspect(2010, 1000), ViewMode::Panorama);
        assert_eq!(ViewMode::for_aspect(1989, 1000), ViewMode::Photo);
        assert_eq!(ViewMode::for_aspect(2011, 1000), ViewMode::Photo);
        assert_eq!(ViewMode::for_aspect(1000, 1000), ViewMode::Photo);
        assert_eq!(ViewMode::for_aspect(1000, 0), ViewMode::Photo);
    }

    #[test]
    fn photo_mode_uses_pan_and_zoom() {
        let mut state = ViewerState::default();
        state.set_mode(ViewMode::Photo);
        state.drag_by(100.0, 50.0);
        assert!(state.pan_x > 0.0 && state.pan_y > 0.0);
        assert_eq!(state.yaw, 0.0);
        state.zoom(2.0);
        assert!(state.photo_zoom > 1.0);
        assert_eq!(state.fov, DEFAULT_FOV);
    }

    #[test]
    fn reset_keeps_view_mode() {
        let mut state = ViewerState::default();
        state.set_mode(ViewMode::Photo);
        state.drag_by(100.0, 0.0);
        state.zoom(2.0);
        state.reset();
        assert_eq!(state.mode, ViewMode::Photo);
        assert_eq!(state.pan_x, 0.0);
        assert_eq!(state.photo_zoom, PHOTO_MIN_ZOOM);
    }
}
