use std::io::{BufReader, Cursor};

use image::{DynamicImage, ImageDecoder};

use super::tonemap::{estimate_exposure, tonemap_to_rgba8};

#[derive(Debug, Clone)]
pub struct RgbaImageData {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaImageData {
    pub fn from_rgba8(image: image::RgbaImage) -> Self {
        let (width, height) = image.dimensions();
        Self {
            width,
            height,
            pixels: image.into_raw(),
        }
    }
}

pub fn decode_rgba(bytes: &[u8], name_hint: &str) -> Result<RgbaImageData, String> {
    let lower = name_hint.to_ascii_lowercase();
    let is_hdr = lower.ends_with(".hdr") || bytes.starts_with(b"#?RADIANCE");

    if is_hdr {
        let decoder = image::codecs::hdr::HdrDecoder::new(BufReader::new(Cursor::new(bytes)))
            .map_err(|e| format!("HDR 解码失败：{e}"))?;
        let meta = decoder.metadata();
        let mut raw = vec![0_u8; decoder.total_bytes() as usize];
        decoder
            .read_image(&mut raw)
            .map_err(|e| format!("HDR 像素读取失败：{e}"))?;
        let pixels: Vec<[f32; 4]> = raw
            .chunks_exact(12)
            .map(|chunk| {
                let r = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let g = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                let b = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
                [r, g, b, 1.0]
            })
            .collect();
        let exposure = estimate_exposure(&pixels);
        let rgba = tonemap_to_rgba8(meta.width, meta.height, &pixels, exposure);
        return Ok(RgbaImageData {
            width: meta.width,
            height: meta.height,
            pixels: rgba,
        });
    }

    let dynamic = image::load_from_memory(bytes).map_err(|e| format!("图片解码失败：{e}"))?;
    match dynamic {
        DynamicImage::ImageRgb32F(img) => {
            let (width, height) = img.dimensions();
            let raw = img.into_raw();
            let pixels: Vec<[f32; 4]> = raw
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2], 1.0])
                .collect();
            let exposure = estimate_exposure(&pixels);
            Ok(RgbaImageData {
                width,
                height,
                pixels: tonemap_to_rgba8(width, height, &pixels, exposure),
            })
        }
        DynamicImage::ImageRgba32F(img) => {
            let (width, height) = img.dimensions();
            let raw = img.into_raw();
            let pixels: Vec<[f32; 4]> = raw
                .chunks_exact(4)
                .map(|c| [c[0], c[1], c[2], c[3]])
                .collect();
            let exposure = estimate_exposure(&pixels);
            Ok(RgbaImageData {
                width,
                height,
                pixels: tonemap_to_rgba8(width, height, &pixels, exposure),
            })
        }
        other => Ok(RgbaImageData::from_rgba8(other.to_rgba8())),
    }
}

#[cfg(test)]
mod tests {
    use super::decode_rgba;

    #[test]
    fn decodes_radiance_hdr_with_tonemap() {
        let mut bytes = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
        bytes.extend_from_slice(&[128, 64, 32, 128, 255, 255, 255, 128]);
        let image = decode_rgba(&bytes, "test.hdr").expect("HDR should decode");
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels.len(), 8);
    }
}
