//! Platform-independent core: image decode + tone mapping + equirectangular
//! ray sampling. Shared by the native (winit/softbuffer) and wasm (canvas)
//! front ends.
//!
//! One ray per screen pixel is cast into a sphere; the hit direction becomes
//! (longitude, latitude) and is used as the texture coordinate into the 2:1
//! equirectangular image.

use std::error::Error;
use std::io::{BufReader, Cursor};

use image::{DynamicImage, Rgba, RgbaImage};

pub const DEFAULT_FOV: f32 = 70.0_f32 * std::f32::consts::PI / 180.0;
pub const MIN_FOV: f32 = 12.0_f32 * std::f32::consts::PI / 180.0;
/// Maximum "backward" pull-back. 170deg approaches a hemisphere and distorts
/// the edges badly; 140deg is wide enough to feel backed off while staying usable.
pub const MAX_FOV: f32 = 140.0_f32 * std::f32::consts::PI / 180.0;
pub const DRAG_SENSITIVITY: f32 = 0.0045;

/// Upper bound for the internal render buffer width. Kept lower on wasm so a
/// single-threaded browser tab stays responsive.
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_BUFFER_WIDTH: u32 = 2560;
#[cfg(target_arch = "wasm32")]
pub const MAX_BUFFER_WIDTH: u32 = 1600;

/// Render scale used while the user is dragging or auto-rotating.
/// The raytrace cost drops quadratically; the browser / desktop compositor
/// scales the smaller buffer back up for display.
pub const INTERACTIVE_SCALE: f32 = 0.7;

/// A decoded panorama. `display` is the ready-to-sample 8-bit sRGB image;
/// `hdr` keeps the linear float data so exposure can be re-tonemapped live.
pub struct Panorama {
    pub display: RgbaImage,
    hdr: Option<HdrSource>,
}

struct HdrSource {
    data: Vec<f32>,
    channels: usize,
    exposure: f32,
}

impl Panorama {
    pub fn exposure(&self) -> f32 {
        self.hdr.as_ref().map(|h| h.exposure).unwrap_or(1.0)
    }

    /// Returns true when re-tonemapping actually happened (HDR/EXR only).
    pub fn adjust_exposure(&mut self, factor: f32) -> bool {
        let Some(hdr) = self.hdr.as_mut() else {
            return false;
        };
        hdr.exposure = (hdr.exposure * factor).clamp(0.01, 200.0);
        let exposure = hdr.exposure;
        let channels = hdr.channels;
        let data = &hdr.data;
        let (w, h) = self.display.dimensions();
        self.display = if channels == 3 {
            tonemap_to_rgba8(
                w,
                h,
                data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 1.0]),
                exposure,
            )
        } else {
            tonemap_to_rgba8(
                w,
                h,
                data.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]),
                exposure,
            )
        };
        true
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.display.dimensions()
    }
}

/// Decode image bytes into a Panorama. Handles Radiance HDR via its dedicated
/// float decoder (the generic `image::load` would clamp HDR to 8-bit LDR).
pub fn load_from_bytes(bytes: &[u8], name_hint: &str) -> Result<Panorama, Box<dyn Error>> {
    if name_hint.to_ascii_lowercase().ends_with(".hdr") || bytes.starts_with(b"#?RADIANCE") {
        let decoder = match image::codecs::hdr::HdrDecoder::new(BufReader::new(Cursor::new(bytes))) {
            Ok(d) => d,
            Err(_) => image::codecs::hdr::HdrDecoder::with_strictness(
                BufReader::new(Cursor::new(bytes)),
                false,
            )?,
        };
        let meta = decoder.metadata();
        let raw = decoder.read_image_hdr()?;
        let data: Vec<f32> = raw
            .iter()
            .flat_map(|p| [p.0[0], p.0[1], p.0[2]])
            .collect();
        let exposure = estimate_exposure(data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 1.0]));
        let display = tonemap_to_rgba8(
            meta.width,
            meta.height,
            data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 1.0]),
            exposure,
        );
        return Ok(Panorama {
            display,
            hdr: Some(HdrSource {
                data,
                channels: 3,
                exposure,
            }),
        });
    }

    let dynamic = image::load_from_memory(bytes)?;
    match dynamic {
        DynamicImage::ImageRgb32F(img) => {
            let (w, h) = img.dimensions();
            let data = img.into_raw();
            let exposure = estimate_exposure(data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 1.0]));
            let display = tonemap_to_rgba8(
                w,
                h,
                data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 1.0]),
                exposure,
            );
            Ok(Panorama {
                display,
                hdr: Some(HdrSource {
                    data,
                    channels: 3,
                    exposure,
                }),
            })
        }
        DynamicImage::ImageRgba32F(img) => {
            let (w, h) = img.dimensions();
            let data = img.into_raw();
            let exposure =
                estimate_exposure(data.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]));
            let display = tonemap_to_rgba8(
                w,
                h,
                data.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]),
                exposure,
            );
            Ok(Panorama {
                display,
                hdr: Some(HdrSource {
                    data,
                    channels: 4,
                    exposure,
                }),
            })
        }
        other => Ok(Panorama {
            display: other.to_rgba8(),
            hdr: None,
        }),
    }
}

/// Log-average luminance: map the scene's average to middle gray.
fn estimate_exposure(pixels: impl Iterator<Item = [f32; 4]>) -> f32 {
    let mut sum = 0.0_f64;
    let mut count = 0_u64;
    for (i, p) in pixels.enumerate() {
        if i % 16 != 0 {
            continue;
        }
        let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        if l.is_finite() && l > 0.0 {
            sum += (l as f64).ln();
            count += 1;
        }
    }
    if count == 0 {
        return 1.0;
    }
    let avg = (sum / count as f64).exp() as f32;
    (0.25 / avg).clamp(0.02, 200.0)
}

fn tonemap_to_rgba8(
    w: u32,
    h: u32,
    pixels: impl Iterator<Item = [f32; 4]>,
    exposure: f32,
) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    for (dst, src) in out.pixels_mut().zip(pixels) {
        let r = srgb_encode(aces(src[0] * exposure));
        let g = srgb_encode(aces(src[1] * exposure));
        let b = srgb_encode(aces(src[2] * exposure));
        *dst = Rgba([
            (r * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (g * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (b * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (src[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        ]);
    }
    out
}

#[inline]
fn aces(x: f32) -> f32 {
    let x = x.max(0.0);
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

#[inline]
fn srgb_encode(x: f32) -> f32 {
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Mutable viewpoint / interaction state, shared by both front ends.
pub struct Viewer {
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub width: u32,
    pub height: u32,
    pub dragging: bool,
    pub last_mouse: Option<(f32, f32)>,
    /// At most two active touches are needed for pinch zoom.
    pub touches: [Option<(u64, (f32, f32))>; 2],
    pub pinch_dist: Option<f32>,
    pub auto_rotate: bool,
}

impl Viewer {
    pub fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            fov: DEFAULT_FOV,
            width: 2,
            height: 2,
            dragging: false,
            last_mouse: None,
            touches: [None, None],
            pinch_dist: None,
            auto_rotate: false,
        }
    }

    pub fn set_buffer_size(&mut self, w: u32, h: u32) {
        self.width = w.max(2);
        self.height = h.max(2);
    }

    pub fn reset(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.fov = DEFAULT_FOV;
    }

    pub fn zoom(&mut self, steps: f32) {
        self.fov = (self.fov * 0.9_f32.powf(steps)).clamp(MIN_FOV, MAX_FOV);
    }

    pub fn update_pinch(&mut self) {
        let mut points = self.touches.iter().flatten().map(|(_, p)| *p);
        match (points.next(), points.next()) {
            (Some(a), Some(b)) => {
                let dx = a.0 - b.0;
                let dy = a.1 - b.1;
                self.pinch_dist = Some((dx * dx + dy * dy).sqrt());
            }
            _ => self.pinch_dist = None,
        }
    }

    /// Insert or update a touch in one of the two fixed slots.
    pub fn set_touch(&mut self, id: u64, point: (f32, f32)) {
        if let Some(slot) = self.touches.iter_mut().find(|slot| slot.map(|t| t.0) == Some(id)) {
            *slot = Some((id, point));
            return;
        }
        if let Some(slot) = self.touches.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some((id, point));
            return;
        }
        self.touches[0] = Some((id, point));
    }

    /// Remove a touch from the fixed slots.
    pub fn remove_touch(&mut self, id: u64) {
        for slot in self.touches.iter_mut() {
            if slot.map(|t| t.0) == Some(id) {
                *slot = None;
                return;
            }
        }
    }

    /// Point currently stored for `id`, if any.
    pub fn touch_point(&self, id: u64) -> Option<(f32, f32)> {
        self.touches
            .iter()
            .flatten()
            .find(|t| t.0 == id)
            .map(|t| t.1)
    }

    /// Number of active touch slots.
    pub fn touch_count(&self) -> usize {
        self.touches.iter().flatten().count()
    }

    pub fn drag_by(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * DRAG_SENSITIVITY;
        self.pitch = (self.pitch + dy * DRAG_SENSITIVITY)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
    }
}

/// Legacy capped buffer size. Kept for callers that intentionally trade
/// full-window coverage for lower CPU load; the desktop front end now uses
/// `buffer_size_exact` so softbuffer always fills the client area.
#[allow(dead_code)]
pub fn buffer_size(width: u32, height: u32) -> (u32, u32) {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let scale = (MAX_BUFFER_WIDTH as f32 / w).min(1.0);
    (
        (w * scale).round().max(2.0) as u32,
        (h * scale).round().max(2.0) as u32,
    )
}

/// Exact 1:1 buffer for a physical window size. Fullscreen MUST use this:
/// softbuffer blits the framebuffer 1:1 into the window and never stretches it,
/// so any downscaling would leave black borders instead of filling the screen.
pub fn buffer_size_exact(width: u32, height: u32) -> (u32, u32) {
    (width.max(1), height.max(1))
}

/// Reduced framebuffer used only while the view is changing. The front end
/// scales this buffer up for display; static frames still use the exact size.
pub fn buffer_size_interactive(width: u32, height: u32) -> (u32, u32) {
    let w = width.max(2) as f32;
    let h = height.max(2) as f32;
    (
        (w * INTERACTIVE_SCALE).round().max(2.0) as u32,
        (h * INTERACTIVE_SCALE).round().max(2.0) as u32,
    )
}

fn column_offsets(w: u32, h: u32, fov: f32) -> Vec<f32> {
    let aspect = w as f32 / h as f32;
    let tan_half = (fov * 0.5).tan();
    (0..w)
        .map(|x| (((x as f32 + 0.5) / w as f32) * 2.0 - 1.0) * aspect * tan_half)
        .collect()
}

/// One ray per output pixel -> sphere direction -> equirectangular UV.
/// `out` is a 0x00RRGGBB u32 buffer (softbuffer / canvas layout).
#[cfg(not(target_arch = "wasm32"))]
pub fn render_panorama(
    img: &RgbaImage,
    out: &mut [u32],
    w: u32,
    h: u32,
    yaw: f32,
    pitch: f32,
    fov: f32,
) {
    let cols = column_offsets(w, h, fov);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .max(1);
    let rows_per_chunk = ((h as usize) + threads - 1) / threads;
    let chunk_pixels = rows_per_chunk * w as usize;
    let cols_ref = &cols;
    std::thread::scope(|scope| {
        for (chunk, pixels) in out.chunks_mut(chunk_pixels).enumerate() {
            let base_row = chunk * rows_per_chunk;
            scope.spawn(move || {
                for (local_y, row) in pixels.chunks_mut(w as usize).enumerate() {
                    render_row(
                        img,
                        row,
                        cols_ref,
                        (base_row + local_y) as u32,
                        w,
                        h,
                        yaw,
                        pitch,
                        fov,
                    );
                }
            });
        }
    });
}

#[cfg(target_arch = "wasm32")]
pub fn render_panorama(
    img: &RgbaImage,
    out: &mut [u32],
    w: u32,
    h: u32,
    yaw: f32,
    pitch: f32,
    fov: f32,
) {
    let cols = column_offsets(w, h, fov);
    for (y, row) in out.chunks_mut(w as usize).enumerate() {
        render_row(img, row, &cols, y as u32, w, h, yaw, pitch, fov);
    }
}

/// Web-only path: render straight into RGBA bytes, skipping the u32
/// framebuffer and the per-frame conversion loop entirely.
#[cfg(target_arch = "wasm32")]
pub fn render_panorama_rgba(
    img: &RgbaImage,
    out: &mut [u8],
    w: u32,
    h: u32,
    yaw: f32,
    pitch: f32,
    fov: f32,
) {
    let cols = column_offsets(w, h, fov);
    for (y, row) in out.chunks_mut(w as usize * 4).enumerate() {
        render_row_rgba(img, row, &cols, y as u32, h, yaw, pitch, fov);
    }
}

#[cfg(target_arch = "wasm32")]
fn render_row_rgba(
    img: &RgbaImage,
    row: &mut [u8],
    cols: &[f32],
    y: u32,
    h: u32,
    yaw: f32,
    pitch: f32,
    fov: f32,
) {
    let tex = img.as_raw();
    let (iw, ih) = img.dimensions();
    let tan_half = (fov * 0.5).tan();
    let cp = pitch.cos();
    let sp = pitch.sin();
    let cy = yaw.cos();
    let sy = yaw.sin();
    let ndc_y = 1.0 - ((y as f32 + 0.5) / h as f32) * 2.0;
    let ry = ndc_y * tan_half;
    let ry2 = ry * ry;

    for (x, rx) in cols.iter().enumerate() {
        let inv_len = 1.0 / (1.0 + rx * rx + ry2).sqrt();
        let nx = rx * inv_len;
        let ny = ry * inv_len;
        let nz = -inv_len;

        let y1 = ny * cp - nz * sp;
        let z1 = ny * sp + nz * cp;
        let x2 = nx * cy + z1 * sy;
        let z2 = -nx * sy + z1 * cy;

        let lon = fast_atan2(x2, -z2);
        let lat = y1.clamp(-1.0, 1.0).asin();
        let mut u = lon / std::f32::consts::TAU + 0.5;
        u -= u.floor();
        let v = (0.5 - lat * std::f32::consts::FRAC_1_PI).clamp(0.0, 0.999_999);

        let c = sample_bilinear(tex, iw, ih, u, v);
        let di = x * 4;
        row[di] = c[0];
        row[di + 1] = c[1];
        row[di + 2] = c[2];
        row[di + 3] = 255;
    }
}

fn render_row(
    img: &RgbaImage,
    row: &mut [u32],
    cols: &[f32],
    y: u32,
    _w: u32,
    h: u32,
    yaw: f32,
    pitch: f32,
    fov: f32,
) {
    let tex = img.as_raw();
    let (iw, ih) = img.dimensions();
    let tan_half = (fov * 0.5).tan();
    let cp = pitch.cos();
    let sp = pitch.sin();
    let cy = yaw.cos();
    let sy = yaw.sin();
    let ndc_y = 1.0 - ((y as f32 + 0.5) / h as f32) * 2.0;
    let ry = ndc_y * tan_half;
    let ry2 = ry * ry;

    for (x, rx) in cols.iter().enumerate() {
        let inv_len = 1.0 / (1.0 + rx * rx + ry2).sqrt();
        let nx = rx * inv_len;
        let ny = ry * inv_len;
        let nz = -inv_len;

        // Pitch then yaw rotation.
        let y1 = ny * cp - nz * sp;
        let z1 = ny * sp + nz * cp;
        let x2 = nx * cy + z1 * sy;
        let z2 = -nx * sy + z1 * cy;

        let lon = fast_atan2(x2, -z2);
        let lat = y1.clamp(-1.0, 1.0).asin();
        let mut u = lon / std::f32::consts::TAU + 0.5;
        u -= u.floor();
        let v = (0.5 - lat * std::f32::consts::FRAC_1_PI).clamp(0.0, 0.999_999);

        let c = sample_bilinear(tex, iw, ih, u, v);
        row[x] = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
    }
}

#[inline]
fn sample_bilinear(tex: &[u8], w: u32, h: u32, u: f32, v: f32) -> [u8; 3] {
    let fx = u * w as f32 - 0.5;
    let fy = v * h as f32 - 0.5;
    let ix = fx.floor();
    let iy = fy.floor();
    let tx = fx - ix;
    let ty = fy - iy;

    let wi = w as i32;
    let hi = h as i32;
    let x0 = (ix as i32).rem_euclid(wi);
    let x1 = (x0 + 1).rem_euclid(wi);
    let y0 = (iy as i32).clamp(0, hi - 1);
    let y1 = (y0 + 1).clamp(0, hi - 1);

    let i00 = ((y0 as usize) * w as usize + x0 as usize) * 4;
    let i10 = ((y0 as usize) * w as usize + x1 as usize) * 4;
    let i01 = ((y1 as usize) * w as usize + x0 as usize) * 4;
    let i11 = ((y1 as usize) * w as usize + x1 as usize) * 4;

    let mut result = [0u8; 3];
    for c in 0..3 {
        let top = tex[i00 + c] as f32 * (1.0 - tx) + tex[i10 + c] as f32 * tx;
        let bottom = tex[i01 + c] as f32 * (1.0 - tx) + tex[i11 + c] as f32 * tx;
        result[c] = (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
    }
    result
}

#[inline]
fn fast_atan2(y: f32, x: f32) -> f32 {
    let ax = x.abs();
    let ay = y.abs();
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let a = if ax > ay { ay / ax } else { ax / ay };
    let s = a * a;
    let mut r = (((-0.046_496_475 * s + 0.159_314_22) * s - 0.327_622_76) * s) * a + a;
    if ay > ax {
        r = std::f32::consts::FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = std::f32::consts::PI - r;
    }
    if y < 0.0 {
        r = -r;
    }
    r
}
