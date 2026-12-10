pub const DEFAULT_FOV: f32 = 70.0_f32 * std::f32::consts::PI / 180.0;
pub const MIN_FOV: f32 = 12.0_f32 * std::f32::consts::PI / 180.0;
pub const MAX_FOV: f32 = 140.0_f32 * std::f32::consts::PI / 180.0;
pub const DRAG_SENSITIVITY: f32 = 0.0045;
pub const AUTO_ROTATE_STEP: f32 = 0.0025;

#[derive(Debug, Clone)]
pub struct ViewerState {
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub auto_rotate: bool,
    pub dirty: bool,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            fov: DEFAULT_FOV,
            auto_rotate: false,
            dirty: true,
        }
    }
}

impl ViewerState {
    pub fn drag_by(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * DRAG_SENSITIVITY;
        self.pitch = (self.pitch + dy * DRAG_SENSITIVITY)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        self.dirty = true;
    }

    pub fn zoom(&mut self, steps: f32) {
        self.fov = (self.fov * 0.9_f32.powf(steps)).clamp(MIN_FOV, MAX_FOV);
        self.dirty = true;
    }

    pub fn zoom_by_ratio(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        self.fov = (self.fov * ratio).clamp(MIN_FOV, MAX_FOV);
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

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn tick_auto_rotate(&mut self) {
        if self.auto_rotate {
            self.yaw -= AUTO_ROTATE_STEP;
            self.dirty = true;
        }
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }
}
