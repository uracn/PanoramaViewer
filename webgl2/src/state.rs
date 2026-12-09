use web_sys::{
    WebGl2RenderingContext, WebGlBuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

pub const DEFAULT_FOV: f32 = 70.0_f32 * std::f32::consts::PI / 180.0;
pub const MIN_FOV: f32 = 12.0_f32 * std::f32::consts::PI / 180.0;
pub const MAX_FOV: f32 = 140.0_f32 * std::f32::consts::PI / 180.0;
pub const DRAG_SENSITIVITY: f32 = 0.0045;

pub struct App {
    pub gl: WebGl2RenderingContext,
    pub program: WebGlProgram,
    pub texture: WebGlTexture,
    #[allow(dead_code)]
    pub buffer: WebGlBuffer,
    pub u_tex: Option<WebGlUniformLocation>,
    pub u_yaw: Option<WebGlUniformLocation>,
    pub u_pitch: Option<WebGlUniformLocation>,
    pub u_fov: Option<WebGlUniformLocation>,
    pub u_aspect: Option<WebGlUniformLocation>,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub dragging: bool,
    pub auto_rotate: bool,
    pub last_mouse: Option<(f32, f32)>,
    pub dirty: bool,
    pub tex_w: u32,
    pub tex_h: u32,
}

impl App {
    pub fn new(
        gl: WebGl2RenderingContext,
        program: WebGlProgram,
        texture: WebGlTexture,
        buffer: WebGlBuffer,
        u_tex: Option<WebGlUniformLocation>,
        u_yaw: Option<WebGlUniformLocation>,
        u_pitch: Option<WebGlUniformLocation>,
        u_fov: Option<WebGlUniformLocation>,
        u_aspect: Option<WebGlUniformLocation>,
    ) -> Self {
        Self {
            gl,
            program,
            texture,
            buffer,
            u_tex,
            u_yaw,
            u_pitch,
            u_fov,
            u_aspect,
            yaw: 0.0,
            pitch: 0.0,
            fov: DEFAULT_FOV,
            dragging: false,
            auto_rotate: false,
            last_mouse: None,
            dirty: true,
            tex_w: 0,
            tex_h: 0,
        }
    }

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

    pub fn reset(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.fov = DEFAULT_FOV;
        self.auto_rotate = false;
        self.dirty = true;
    }
}
