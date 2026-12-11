use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::{ComInterface, PCWSTR};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS, HGDIOBJ, RGBQUAD, BI_RGB,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY,
};

struct ComGuard(bool);

impl ComGuard {
    fn new() -> Self {
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        Self(initialized)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

thread_local! {
    static COM: ComGuard = ComGuard::new();
}

fn rgba_from_hbitmap(bitmap_handle: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<(Vec<u8>, u32, u32)> {
    let mut bitmap = BITMAP::default();
    let object_size = size_of::<BITMAP>() as i32;
    if unsafe { GetObjectW(HGDIOBJ::from(bitmap_handle), object_size, Some(&mut bitmap as *mut _ as *mut c_void)) } != object_size {
        return None;
    }

    let width = bitmap.bmWidth.max(1) as u32;
    let height = bitmap.bmHeight.unsigned_abs().max(1);
    let mut bgra = vec![0_u8; width as usize * height as usize * 4];
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [RGBQUAD::default()],
    };

    let hdc = unsafe { GetDC(HWND::default()) };
    let lines = unsafe {
        GetDIBits(
            hdc,
            bitmap_handle,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        ReleaseDC(HWND::default(), hdc);
        DeleteObject(HGDIOBJ::from(bitmap_handle));
    }
    if lines == 0 {
        return None;
    }

    let mut rgba = vec![0_u8; bgra.len()];
    for (pixel, source) in rgba.chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
        pixel[0] = source[2];
        pixel[1] = source[1];
        pixel[2] = source[0];
        pixel[3] = source[3];
    }
    Some((rgba, width, height))
}

pub fn thumbnail_rgba(path: &Path, max_width: u32, max_height: u32) -> Option<(Vec<u8>, u32, u32)> {
    COM.with(|_| {});
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let item: IShellItem = unsafe {
        SHCreateItemFromParsingName(PCWSTR::from_raw(wide.as_ptr()), None).ok()?
    };
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let handle = unsafe {
        factory
            .GetImage(
                SIZE {
                    cx: max_width as i32,
                    cy: max_height as i32,
                },
                SIIGBF_THUMBNAILONLY,
            )
            .ok()?
    };
    let (pixels, width, height) = rgba_from_hbitmap(handle)?;
    if width <= max_width && height <= max_height {
        return Some((pixels, width, height));
    }
    let image = image::RgbaImage::from_raw(width, height, pixels)?;
    let thumbnail = image::imageops::thumbnail(&image, max_width, max_height);
    Some((thumbnail.as_raw().to_vec(), thumbnail.width(), thumbnail.height()))
}
