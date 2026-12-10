use std::cell::RefCell;
use std::ffi::c_void;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jobject};
use jni::JNIEnv;
use ndk::native_window::NativeWindow;

use crate::core::{
    decode::{decode_rgba, RgbaImageData},
    state::ViewerState,
};
use crate::renderer::{create_instance, create_surface_from_window, Renderer};

struct AndroidViewer {
    instance: wgpu::Instance,
    image: Option<RgbaImageData>,
    state: ViewerState,
    renderer: Option<Renderer<'static>>,
    native_window: Option<NativeWindow>,
    width: u32,
    height: u32,
}

impl AndroidViewer {
    fn new() -> Self {
        Self {
            instance: create_instance(),
            image: None,
            state: ViewerState::default(),
            renderer: None,
            native_window: None,
            width: 1,
            height: 1,
        }
    }

    fn upload_image(&mut self) {
        if let (Some(renderer), Some(image)) = (&mut self.renderer, &self.image) {
            if let Err(error) = renderer.upload_rgba(&image.pixels, image.width, image.height) {
                eprintln!("上传纹理失败：{error}");
                return;
            }
            self.state.dirty = true;
        }
    }

    fn ensure_renderer(&mut self, window: Option<NativeWindow>) {
        if self.renderer.is_some() {
            return;
        }
        let window = match window {
            Some(window) => window,
            None => return,
        };
        self.width = window.width().max(1) as u32;
        self.height = window.height().max(1) as u32;

        let surface = unsafe {
            create_surface_from_window(&self.instance, window.ptr().as_ptr() as *mut c_void)
        };
        let surface = match surface {
            Ok(surface) => surface,
            Err(error) => {
                eprintln!("创建 Android surface 失败：{error}");
                return;
            }
        };
        let renderer = pollster::block_on(Renderer::new(
            &self.instance,
            surface,
            self.width,
            self.height,
        ));
        match renderer {
            Ok(renderer) => {
                self.renderer = Some(renderer);
                self.native_window = Some(window);
                self.upload_image();
            }
            Err(error) => eprintln!("初始化 Android 渲染器失败：{error}"),
        }
    }
}

thread_local! {
    static VIEWER: RefCell<AndroidViewer> = RefCell::new(AndroidViewer::new());
}

fn with_viewer<T>(fun: impl FnOnce(&mut AndroidViewer) -> T) -> T {
    VIEWER.with(|viewer| fun(&mut viewer.borrow_mut()))
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeSurfaceCreated(
    env: JNIEnv,
    _class: JClass,
    surface: jobject,
) -> jboolean {
    let window = unsafe { NativeWindow::from_surface(env.get_raw().cast(), surface) };
    match window {
        Some(window) => {
            with_viewer(|viewer| viewer.ensure_renderer(Some(window)));
            1
        }
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeSurfaceChanged(
    env: JNIEnv,
    _class: JClass,
    surface: jobject,
    width: jint,
    height: jint,
) {
    let window = unsafe { NativeWindow::from_surface(env.get_raw().cast(), surface) };
    with_viewer(|viewer| {
        if viewer.renderer.is_none() {
            viewer.ensure_renderer(window);
        } else {
            viewer.width = width.max(1) as u32;
            viewer.height = height.max(1) as u32;
            if let Some(renderer) = &mut viewer.renderer {
                renderer.resize(viewer.width, viewer.height);
            }
            viewer.state.dirty = true;
        }
    });
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeSurfaceDestroyed(
    _env: JNIEnv,
    _class: JClass,
) {
    with_viewer(|viewer| {
        viewer.renderer = None;
        viewer.native_window = None;
    });
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeRenderFrame(
    _env: JNIEnv,
    _class: JClass,
) {
    with_viewer(|viewer| {
        if viewer.renderer.is_none() || (!viewer.state.dirty && !viewer.state.auto_rotate) {
            return;
        }
        if let Some(renderer) = &mut viewer.renderer {
            if let Err(error) = renderer.render(&mut viewer.state) {
                eprintln!("Android 渲染失败：{error}");
            }
        }
    });
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeLoadPath(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) -> jboolean {
    let path: String = match env.get_string(&path) {
        Ok(value) => value.into(),
        Err(error) => {
            eprintln!("读取 JNI 路径失败：{error}");
            return 0;
        }
    };
    let bytes = match std::fs::read(&path) {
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
                viewer.upload_image();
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
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeDrag(
    _env: JNIEnv,
    _class: JClass,
    dx: f32,
    dy: f32,
) {
    with_viewer(|viewer| viewer.state.drag_by(dx, dy));
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeZoom(
    _env: JNIEnv,
    _class: JClass,
    ratio: f32,
) {
    with_viewer(|viewer| viewer.state.zoom_by_ratio(ratio));
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeReset(
    _env: JNIEnv,
    _class: JClass,
) {
    with_viewer(|viewer| viewer.state.reset());
}

#[no_mangle]
pub extern "system" fn Java_com_example_wgpupanorama_MainActivity_nativeHasImage(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    with_viewer(|viewer| if viewer.image.is_some() { 1 } else { 0 })
}
