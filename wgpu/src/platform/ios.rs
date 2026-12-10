use std::ffi::CStr;
use std::os::raw::{c_char, c_float, c_int};
use std::sync::Mutex;

use crate::core::{
    decode::{decode_rgba, RgbaImageData},
    state::ViewerState,
};

struct IosViewer {
    image: Option<RgbaImageData>,
    state: ViewerState,
}

static VIEWER: Mutex<Option<IosViewer>> = Mutex::new(None);

fn with_viewer<T>(fun: impl FnOnce(&mut IosViewer) -> T) -> T {
    let mut guard = VIEWER.lock().expect("viewer mutex poisoned");
    let viewer = guard.get_or_insert_with(|| IosViewer {
        image: None,
        state: ViewerState::default(),
    });
    fun(viewer)
}

#[no_mangle]
pub extern "C" fn pano_load_path(path: *const c_char) -> c_int {
    if path.is_null() {
        return 0;
    }
    let path = unsafe { CStr::from_ptr(path) }
        .to_str()
        .unwrap_or_default();
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("读取文件失败：{error}");
            return 0;
        }
    };
    let name = path.rsplit('/').next().unwrap_or("panorama");
    match decode_rgba(&bytes, name) {
        Ok(image) => {
            with_viewer(|viewer| {
                viewer.image = Some(image);
                viewer.state.dirty = true;
            });
            1
        }
        Err(error) => {
            eprintln!("解码失败：{error}");
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn pano_drag(dx: c_float, dy: c_float) {
    with_viewer(|viewer| viewer.state.drag_by(dx, dy));
}

#[no_mangle]
pub extern "C" fn pano_zoom(ratio: c_float) {
    with_viewer(|viewer| viewer.state.zoom_by_ratio(ratio));
}

#[no_mangle]
pub extern "C" fn pano_reset() {
    with_viewer(|viewer| viewer.state.reset());
}

#[no_mangle]
pub extern "C" fn pano_has_image() -> c_int {
    with_viewer(|viewer| if viewer.image.is_some() { 1 } else { 0 })
}
