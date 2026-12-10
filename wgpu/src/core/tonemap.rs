#[inline]
pub fn aces(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

#[inline]
pub fn srgb_encode(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

pub fn estimate_exposure(pixels: &[[f32; 4]]) -> f32 {
    let mut sum = 0.0_f64;
    let mut count = 0_u64;
    for (index, pixel) in pixels.iter().enumerate() {
        if index % 16 != 0 {
            continue;
        }
        let luminance = 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2];
        if luminance.is_finite() && luminance > 0.0 {
            sum += (luminance as f64).ln();
            count += 1;
        }
    }
    if count == 0 {
        return 1.0;
    }
    let average = (sum / count as f64).exp() as f32;
    (0.25 / average).clamp(0.02, 200.0)
}

pub fn tonemap_to_rgba8(width: u32, height: u32, pixels: &[[f32; 4]], exposure: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for pixel in pixels {
        let r = srgb_encode(aces(pixel[0] * exposure));
        let g = srgb_encode(aces(pixel[1] * exposure));
        let b = srgb_encode(aces(pixel[2] * exposure));
        let a = pixel[3].clamp(0.0, 1.0);
        out.extend_from_slice(&[
            (r * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (g * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (b * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
            (a * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
        ]);
    }
    out
}
