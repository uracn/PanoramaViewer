//! Native front end for Windows / macOS / Linux.
//! winit handles events, softbuffer presents a CPU framebuffer (no GPU stack).

use std::error::Error;
use std::fs;
use std::num::NonZeroU32;

use crate::core::{self, Panorama, Viewer};
use crate::platform;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

type SbSurface = softbuffer::Surface<winit::event_loop::OwnedDisplayHandle, std::rc::Rc<Window>>;

pub fn run() -> Result<(), Box<dyn Error>> {
    let src = match std::env::args().nth(1) {
        Some(arg) => arg,
        None => {
            let path = platform::pick_image_file()
                .ok_or_else(|| "未选择文件，已退出。".to_string())?;
            path.to_string_lossy().into_owned()
        }
    };

    let bytes = if src.starts_with("http://") || src.starts_with("https://") {
        platform::download(&src)?
    } else {
        fs::read(&src)?
    };

    let panorama = core::load_from_bytes(&bytes, &src)?;
    let (iw, ih) = panorama.dimensions();
    println!("[panorama-viewer] image: {iw}x{ih} (equirectangular 2:1 expected)");
    println!("[panorama-viewer] exposure: {:.2}", panorama.exposure());
    println!(
        "[panorama-viewer] controls: drag=grab&drag, wheel=zoom, arrows=rotate, +/-=zoom, \
         [/]=exposure, Space=auto-rotate, F=fullscreen, R=reset, Esc=quit"
    );

    let event_loop = EventLoop::new()?;
    // Event-driven: only redraw when the view actually changes. Poll +
    // unconditional request_redraw() kept every core raytracing at 100%.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        panorama,
        viewer: Viewer::new(),
        window: None,
        surface: None,
        scratch: Vec::new(),
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

struct App {
    panorama: Panorama,
    viewer: Viewer,
    window: Option<std::rc::Rc<Window>>,
    surface: Option<SbSurface>,
    /// Lower-resolution raytrace target used while dragging / auto-rotating.
    scratch: Vec<u32>,
}

impl App {
    /// Sync the framebuffer to the window's *current* physical size.
    /// Queried every frame (not just on Resized) so fullscreen transitions,
    /// which do not always emit a Resized event, still get an exact match.
    /// In fullscreen we keep a 1:1 buffer because softbuffer blits 1:1 and
    /// never stretches a smaller buffer to cover the window.
    fn sync_size(&mut self) {
        let (Some(window), Some(surface)) = (self.window.as_ref(), self.surface.as_mut()) else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        // softbuffer blits the CPU framebuffer 1:1 into the window client area.
        // Any cap or stale size leaves an unpainted border, especially in
        // fullscreen where Resized may not be emitted. Always track the
        // window's exact physical pixel size.
        let (bw, bh) = core::buffer_size_exact(size.width, size.height);
        if bw == self.viewer.width && bh == self.viewer.height {
            return;
        }
        eprintln!(
            "[panorama-viewer] framebuffer resize: {}x{} -> {}x{}",
            self.viewer.width, self.viewer.height, bw, bh
        );
        if let Err(err) = surface.resize(
            NonZeroU32::new(bw).unwrap(),
            NonZeroU32::new(bh).unwrap(),
        ) {
            eprintln!("[panorama-viewer] resize error: {err}");
            return;
        }
        self.viewer.set_buffer_size(bw, bh);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, elwt: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = std::rc::Rc::new(
            elwt.create_window(
                WindowAttributes::default()
                    .with_title("Panorama Viewer - equirectangular")
                    .with_inner_size(LogicalSize::new(1024u32, 640u32)),
            )
            .expect("failed to create window"),
        );
        let context = softbuffer::Context::new(elwt.owned_display_handle())
            .expect("failed to create softbuffer context");
        let mut surface = softbuffer::Surface::new(&context, window.clone())
            .expect("failed to create softbuffer surface");

        let size = window.inner_size();
        let (bw, bh) = core::buffer_size_exact(size.width, size.height);
        surface
            .resize(NonZeroU32::new(bw).unwrap(), NonZeroU32::new(bh).unwrap())
            .expect("failed to resize surface");
        self.viewer.set_buffer_size(bw, bh);

        self.surface = Some(surface);
        self.window = Some(window);
    }

    fn window_event(&mut self, elwt: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if id != window.id() {
            return;
        }

        match event {
            WindowEvent::CloseRequested => elwt.exit(),

            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 {
                    return;
                }
                self.sync_size();
                window.request_redraw();
            }

            WindowEvent::MouseInput { button, state, .. } => {
                if button == MouseButton::Left {
                    self.viewer.dragging = state == ElementState::Pressed;
                    if !self.viewer.dragging {
                        self.viewer.last_mouse = None;
                    }
                    window.request_redraw();
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                let pos = (position.x as f32, position.y as f32);
                if self.viewer.dragging {
                    if let Some((lx, ly)) = self.viewer.last_mouse {
                        self.viewer.drag_by(pos.0 - lx, pos.1 - ly);
                        window.request_redraw();
                    }
                    self.viewer.last_mouse = Some(pos);
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 24.0,
                };
                self.viewer.zoom(amount);
                window.request_redraw();
            }

            WindowEvent::Touch(touch) => match touch.phase {
                TouchPhase::Started => {
                    self.viewer.set_touch(
                        touch.id,
                        (touch.location.x as f32, touch.location.y as f32),
                    );
                    self.viewer.update_pinch();
                }
                TouchPhase::Moved => {
                    let cur = (touch.location.x as f32, touch.location.y as f32);
                    let single = self.viewer.touch_count() == 1;
                    let last = self.viewer.touch_point(touch.id);
                    if single {
                        if let Some((lx, ly)) = last {
                            self.viewer.drag_by(cur.0 - lx, cur.1 - ly);
                        }
                    }
                    self.viewer.set_touch(touch.id, cur);
                    let prev = self.viewer.pinch_dist;
                    self.viewer.update_pinch();
                    if let (Some(prev), Some(now)) = (prev, self.viewer.pinch_dist) {
                        if prev > 0.0 && now > 0.0 {
                            self.viewer.fov =
                                (self.viewer.fov * prev / now).clamp(core::MIN_FOV, core::MAX_FOV);
                        }
                    }
                    window.request_redraw();
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    self.viewer.remove_touch(touch.id);
                    self.viewer.update_pinch();
                }
            },

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::Escape => elwt.exit(),
                        KeyCode::ArrowLeft => self.viewer.yaw += 0.09,
                        KeyCode::ArrowRight => self.viewer.yaw -= 0.09,
                        KeyCode::ArrowUp => {
                            self.viewer.pitch = (self.viewer.pitch + 0.09)
                                .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
                        }
                        KeyCode::ArrowDown => {
                            self.viewer.pitch = (self.viewer.pitch - 0.09)
                                .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
                        }
                        KeyCode::Equal => self.viewer.zoom(1.0),
                        KeyCode::Minus => self.viewer.zoom(-1.0),
                        KeyCode::BracketLeft => {
                            if self.panorama.adjust_exposure(1.0 / 1.25) {
                                println!(
                                    "[panorama-viewer] exposure: {:.2}",
                                    self.panorama.exposure()
                                );
                            } else {
                                return;
                            }
                        }
                        KeyCode::BracketRight => {
                            if self.panorama.adjust_exposure(1.25) {
                                println!(
                                    "[panorama-viewer] exposure: {:.2}",
                                    self.panorama.exposure()
                                );
                            } else {
                                return;
                            }
                        }
                        KeyCode::Space => {
                            self.viewer.auto_rotate = !self.viewer.auto_rotate;
                            // Start the rotation loop immediately when enabling.
                            window.request_redraw();
                            return;
                        }
                        KeyCode::KeyR => self.viewer.reset(),
                        KeyCode::KeyF => {
                            if window.fullscreen().is_some() {
                                window.set_fullscreen(None);
                            } else {
                                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                            }
                            // Resize now so the next frame already uses the
                            // correct (1:1 in fullscreen) framebuffer size.
                            self.sync_size();
                        }
                        _ => return,
                    }
                    window.request_redraw();
                }
            }

            WindowEvent::RedrawRequested => {
                // Always re-sync before drawing: fullscreen transitions may not
                // emit Resized, and a 1:1 buffer is required to fill the screen.
                self.sync_size();
                if self.viewer.auto_rotate {
                    self.viewer.yaw -= 0.0025;
                }
                if let Some(surface) = self.surface.as_mut() {
                    match surface.buffer_mut() {
                        Ok(mut buffer) => {
                            let w = buffer.width().get();
                            let h = buffer.height().get();
                            let interactive = self.viewer.dragging || self.viewer.auto_rotate;
                            if interactive {
                                let (rw, rh) = core::buffer_size_interactive(w, h);
                                self.scratch.resize((rw as usize) * (rh as usize), 0);
                                core::render_panorama(
                                    &self.panorama.display,
                                    &mut self.scratch,
                                    rw,
                                    rh,
                                    self.viewer.yaw,
                                    self.viewer.pitch,
                                    self.viewer.fov,
                                );
                                upscale_nearest(&self.scratch, rw, rh, &mut buffer, w, h);
                            } else {
                                core::render_panorama(
                                    &self.panorama.display,
                                    &mut buffer,
                                    w,
                                    h,
                                    self.viewer.yaw,
                                    self.viewer.pitch,
                                    self.viewer.fov,
                                );
                            }
                            if let Err(err) = buffer.present() {
                                eprintln!("[panorama-viewer] present error: {err}");
                                elwt.exit();
                            }
                        }
                        Err(err) => {
                            eprintln!("[panorama-viewer] buffer error: {err}");
                            elwt.exit();
                        }
                    }
                }
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, _elwt: &ActiveEventLoop) {
        // Only auto-rotate keeps the loop alive. With ControlFlow::Wait an
        // idle viewer now blocks in the OS event loop at ~0% CPU.
        if self.viewer.auto_rotate {
            if let Some(window) = self.window.as_ref() {
                window.request_redraw();
            }
        }
    }
}

fn upscale_nearest(src: &[u32], sw: u32, sh: u32, dst: &mut [u32], dw: u32, dh: u32) {
    for y in 0..dh {
        let sy = ((y * sh) / dh).min(sh - 1) as usize;
        let src_row = &src[sy * sw as usize..(sy + 1) * sw as usize];
        let dst_row = &mut dst[y as usize * dw as usize..(y as usize + 1) * dw as usize];
        for x in 0..dw {
            let sx = ((x * sw) / dw).min(sw - 1) as usize;
            dst_row[x as usize] = src_row[sx];
        }
    }
}
