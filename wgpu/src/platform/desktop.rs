use std::error::Error;
use std::path::Path;

use winit::{
    event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Icon, Theme, WindowBuilder},
};

use crate::core::{decode::decode_rgba, state::ViewerState};
use crate::renderer::{create_instance, create_surface, Renderer};

pub fn show_error(title: &str, message: &str) {
    eprintln!("{title}：{message}");
    let _ = rfd::MessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

/// 从内嵌品牌图标解码窗口图标（标题栏/任务栏），失败时返回 None 回退到 exe 图标。
fn load_window_icon() -> Option<Icon> {
    let image = image::load_from_memory(include_bytes!("../../web/icon-512.png")).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

fn load_path(renderer: &mut Renderer<'_>, state: &mut ViewerState, path: &Path) {
    match std::fs::read(path) {
        Ok(bytes) => {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("panorama");
            match decode_rgba(&bytes, name) {
                Ok(image) => {
                    if let Err(error) = renderer.upload_rgba(&image.pixels, image.width, image.height) {
                        eprintln!("上传纹理失败：{error}");
                        return;
                    }
                    state.dirty = true;
                    println!("已加载：{} ({}x{})", name, image.width, image.height);
                }
                Err(error) => eprintln!("解码失败：{error}"),
            }
        }
        Err(error) => eprintln!("读取文件失败：{error}"),
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let window: &'static winit::window::Window = Box::leak(Box::new(
        WindowBuilder::new()
            .with_title("全景浏览器 · wgpu")
            .with_inner_size(winit::dpi::LogicalSize::new(1280_u32, 800_u32))
            .with_visible(false)
            .with_window_icon(load_window_icon())
            .build(&event_loop)?,
    ));

    let instance = create_instance();
    let surface = create_surface(&instance, window)?;
    let size = window.inner_size();
    let mut renderer = pollster::block_on(Renderer::new(
        &instance,
        surface,
        size.width.max(1),
        size.height.max(1),
    ))?;
    let mut state = ViewerState::default();
    renderer.set_theme(window.theme() == Some(Theme::Dark));
    // 先呈现一帧主题色占位背景，再显示窗口，避免启动时露出白色窗口底色。
    let _ = renderer.render(&mut state);
    window.set_visible(true);

    let mut initial_path = std::env::args().nth(1).map(std::path::PathBuf::from);
    if initial_path.is_none() {
        initial_path = rfd::FileDialog::new()
            .add_filter("全景图片", &["jpg", "jpeg", "png", "webp", "hdr", "exr"])
            .pick_file();
    }
    if let Some(path) = initial_path {
        load_path(&mut renderer, &mut state, &path);
    } else {
        println!("未选择文件；可拖拽图片到窗口，或使用命令行参数传入路径。");
    }
    // 兜底：确保事件循环至少渲染一帧，避免预渲染后窗口停留在未合成的画面。
    state.dirty = true;

    let mut dragging = false;
    let mut last_cursor = (0.0_f32, 0.0_f32);

    event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Poll);

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => elwt.exit(),
                WindowEvent::Resized(size) => {
                    renderer.resize(size.width.max(1), size.height.max(1));
                    state.dirty = true;
                }
                WindowEvent::ScaleFactorChanged { .. } => {}
                WindowEvent::CursorMoved { position, .. } => {
                    let current = (position.x as f32, position.y as f32);
                    if dragging {
                        state.drag_by(current.0 - last_cursor.0, current.1 - last_cursor.1);
                    }
                    last_cursor = current;
                }
                WindowEvent::MouseInput { button, state: input_state, .. } => {
                    if button == MouseButton::Left {
                        dragging = input_state == ElementState::Pressed;
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => match delta {
                    MouseScrollDelta::LineDelta(_, y) => state.zoom(-y),
                    MouseScrollDelta::PixelDelta(position) => state.zoom(-position.y as f32 / 100.0),
                },
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed {
                        handle_key(&event, &window, &mut state, elwt);
                    }
                }
                WindowEvent::DroppedFile(path) => load_path(&mut renderer, &mut state, &path),
                WindowEvent::ThemeChanged(theme) => {
                    renderer.set_theme(theme == Theme::Dark);
                    state.dirty = true;
                }
                WindowEvent::RedrawRequested => {
                    if let Err(error) = renderer.render(&mut state) {
                        show_error("渲染失败", &error);
                        elwt.exit();
                    }
                }
                _ => {}
            },
            Event::AboutToWait => {
                if state.dirty || state.auto_rotate {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    })?;

    Ok(())
}

fn handle_key(
    key: &KeyEvent,
    window: &winit::window::Window,
    state: &mut ViewerState,
    elwt: &EventLoopWindowTarget<()>,
) {
    match key.physical_key {
        PhysicalKey::Code(KeyCode::ArrowLeft) => state.rotate_by(-0.09, 0.0),
        PhysicalKey::Code(KeyCode::ArrowRight) => state.rotate_by(0.09, 0.0),
        PhysicalKey::Code(KeyCode::ArrowUp) => state.rotate_by(0.0, 0.09),
        PhysicalKey::Code(KeyCode::ArrowDown) => state.rotate_by(0.0, -0.09),
        PhysicalKey::Code(KeyCode::Equal | KeyCode::NumpadAdd) => state.zoom(1.0),
        PhysicalKey::Code(KeyCode::Minus | KeyCode::NumpadSubtract) => state.zoom(-1.0),
        PhysicalKey::Code(KeyCode::Space) => state.toggle_auto_rotate(),
        PhysicalKey::Code(KeyCode::KeyR) => state.reset(),
        PhysicalKey::Code(KeyCode::KeyF) => {
            let fullscreen = if window.fullscreen().is_some() {
                None
            } else {
                Some(Fullscreen::Borderless(None))
            };
            window.set_fullscreen(fullscreen);
        }
        PhysicalKey::Code(KeyCode::Escape) => elwt.exit(),
        _ => {}
    }
}
