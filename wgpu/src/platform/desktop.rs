use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender, TryRecvError};

use winit::{
    event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Icon, Theme, WindowBuilder},
};

use crate::core::{decode::decode_rgba, state::ViewerState};
use crate::renderer::{create_instance, create_surface, PreviewAction, Renderer};

#[cfg(target_os = "windows")]
#[path = "windows_thumb.rs"]
mod windows_thumb;

#[cfg(target_os = "windows")]
mod native_dialog {
    use std::ffi::c_void;
    use std::path::PathBuf;

    #[repr(C)]
    struct OpenFileNameW {
        struct_size: u32,
        hwnd_owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        def_ext: *const u16,
        cust_data: isize,
        hook: Option<unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize>,
        template_name: *const u16,
        reserved: *mut c_void,
        reserved2: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    }


    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn pick_image_file() -> Option<PathBuf> {
        let mut file = vec![0_u16; 32_768];
        let filter = wide(
            "All (*.*)\0*.*\0JPEG (*.jpg;*.jpeg)\0*.jpg;*.jpeg\0PNG (*.png)\0*.png\0WEBP (*.webp)\0*.webp\0HDR (*.hdr)\0*.hdr\0EXR (*.exr)\0*.exr\0\0",
        );
        let title = wide("选择全景图（2:1 等距柱状 JPG / PNG / HDR / EXR）");
        let initial_dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|home| home.join("Downloads"))
            .filter(|path| path.is_dir())
            .map(|path| wide(&path.to_string_lossy()));

        let mut ofn: OpenFileNameW = unsafe { std::mem::zeroed() };
        ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
        ofn.filter = filter.as_ptr();
        ofn.filter_index = 1;
        ofn.file = file.as_mut_ptr();
        ofn.max_file = file.len() as u32;
        if let Some(dir) = &initial_dir {
            ofn.initial_dir = dir.as_ptr();
        }
        ofn.title = title.as_ptr();
        // OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_EXPLORER
        ofn.flags = 0x0000_0800 | 0x0000_1000 | 0x0008_0000;

        let ok = unsafe { GetOpenFileNameW(&mut ofn) } != 0;
        if !ok {
            return None;
        }
        let len = file.iter().position(|value| *value == 0).unwrap_or(file.len());
        let selected = String::from_utf16_lossy(&file[..len]);
        if selected.is_empty() {
            None
        } else {
            Some(PathBuf::from(selected))
        }
    }
}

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

fn load_path(renderer: &mut Renderer<'_>, state: &mut ViewerState, path: &Path) -> bool {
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
                        return false;
                    }
                    state.dirty = true;
                    println!("已加载：{} ({}x{})", name, image.width, image.height);
                    true
                }
                Err(error) => {
                    eprintln!("解码失败：{error}");
                    false
                }
            }
        }
        Err(error) => {
            eprintln!("读取文件失败：{error}");
            false
        }
    }
}

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "hdr", "exr"];

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|ext| {
            let ext = ext.to_ascii_lowercase();
            IMAGE_EXTENSIONS.contains(&ext.as_str())
        })
        .unwrap_or(false)
}

fn pick_image(window: &winit::window::Window) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let _ = window;
        native_dialog::pick_image_file()
    }
    #[cfg(not(target_os = "windows"))]
    {
        rfd::FileDialog::new()
            .set_parent(window)
            .add_filter("全景图片", IMAGE_EXTENSIONS)
            .pick_file()
    }
}

fn pick_directory(window: &winit::window::Window) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_parent(window)
        .pick_folder()
}

fn decode_thumbnail(path: &Path, max_width: u32, max_height: u32) -> (Vec<u8>, u32, u32) {
    #[cfg(target_os = "windows")]
    if let Some(result) = windows_thumb::thumbnail_rgba(path, max_width, max_height) {
        return result;
    }

    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("panorama");
    match std::fs::read(path) {
        Ok(bytes) => {
            if let Ok(image) = decode_rgba(&bytes, name) {
                if let Some(source) = image::RgbaImage::from_raw(image.width, image.height, image.pixels) {
                    let thumbnail = image::imageops::thumbnail(&source, max_width, max_height);
                    return (thumbnail.as_raw().to_vec(), thumbnail.width(), thumbnail.height());
                }
            }
        }
        Err(error) => eprintln!("读取缩略图失败：{name}：{error}"),
    }
    (vec![80, 80, 80, 255], 1, 1)
}

enum GalleryMessage {
    Begin {
        job: u64,
        files: Vec<PathBuf>,
        active_index: usize,
    },
    MainImage {
        job: u64,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
    },
    Thumbnail {
        job: u64,
        index: usize,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
    },
    Done {
        job: u64,
        count: usize,
    },
}

fn reset_gallery(renderer: &mut Renderer<'_>, paths: &mut Vec<PathBuf>, state: &mut ViewerState) {
    renderer.clear_previews();
    paths.clear();
    state.dirty = true;
}

fn start_gallery_scan(tx: Sender<GalleryMessage>, job: u64, root: PathBuf, active_path: Option<PathBuf>) {
    std::thread::spawn(move || {
        let mut files: Vec<PathBuf> = if root.is_dir() {
            match std::fs::read_dir(&root) {
                Ok(entries) => entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.is_file() && is_supported_image(path))
                    .collect(),
                Err(error) => {
                    eprintln!("读取文件夹失败：{error}");
                    let _ = tx.send(GalleryMessage::Done { job, count: 0 });
                    return;
                }
            }
        } else if is_supported_image(&root) {
            vec![root.clone()]
        } else {
            Vec::new()
        };
        files.sort();

        if files.is_empty() {
            println!("文件夹中没有支持的图片：{}", root.display());
            let _ = tx.send(GalleryMessage::Done { job, count: 0 });
            return;
        }

        let active_index = active_path
            .as_ref()
            .and_then(|active| files.iter().position(|path| path == active))
            .unwrap_or(0);
        let _ = tx.send(GalleryMessage::Begin {
            job,
            files: files.clone(),
            active_index,
        });

        let main_path = active_path.as_ref().unwrap_or(&files[0]);
        let main_name = main_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("panorama");
        match std::fs::read(main_path) {
            Ok(bytes) => match decode_rgba(&bytes, main_name) {
                Ok(image) => {
                    let _ = tx.send(GalleryMessage::MainImage {
                        job,
                        pixels: image.pixels,
                        width: image.width,
                        height: image.height,
                    });
                }
                Err(error) => eprintln!("主图解码失败：{main_name}：{error}"),
            },
            Err(error) => eprintln!("主图读取失败：{main_name}：{error}"),
        }

        for (index, path) in files.iter().enumerate() {
            let (pixels, width, height) = decode_thumbnail(path, 128, 88);
            let _ = tx.send(GalleryMessage::Thumbnail {
                job,
                index,
                pixels,
                width,
                height,
            });
        }
        let _ = tx.send(GalleryMessage::Done { job, count: files.len() });
    });
}

fn handle_gallery_message(
    message: GalleryMessage,
    current_job: u64,
    renderer: &mut Renderer<'_>,
    paths: &mut Vec<PathBuf>,
    state: &mut ViewerState,
) {
    match message {
        GalleryMessage::Begin { job, files, active_index } if job == current_job => {
            renderer.set_preview_count(files.len());
            *paths = files;
            renderer.set_previews_visible(true);
            renderer.set_active_preview(active_index);
            state.dirty = true;
            println!("正在读取 {} 张图片…", paths.len());
        }
        GalleryMessage::MainImage { job, pixels, width, height } if job == current_job => {
            match renderer.upload_rgba(&pixels, width, height) {
                Ok(()) => state.dirty = true,
                Err(error) => eprintln!("上传主图失败：{error}"),
            }
        }
        GalleryMessage::Thumbnail { job, index, pixels, width, height } if job == current_job => {
            if index < paths.len() {
                if let Err(error) = renderer.replace_preview(index, &pixels, width, height) {
                    eprintln!("上传缩略图失败：{error}");
                }
                state.dirty = true;
            }
        }
        GalleryMessage::Done { job, count } if job == current_job => {
            println!("已读取 {count} 张图片");
        }
        _ => {}
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let mut initial_path = std::env::args().nth(1).map(PathBuf::from);
    #[cfg(target_os = "windows")]
    let startup_dialog_cancelled = if initial_path.is_none() {
        let picked = native_dialog::pick_image_file();
        let cancelled = picked.is_none();
        initial_path = picked;
        cancelled
    } else {
        false
    };
    #[cfg(not(target_os = "windows"))]
    let startup_dialog_cancelled = false;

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

    let (tx, rx) = mpsc::channel::<GalleryMessage>();
    let mut gallery_paths: Vec<PathBuf> = Vec::new();
    let mut job: u64 = 0;
    #[cfg(not(target_os = "windows"))]
    let show_startup_dialog = initial_path.is_none();
    #[cfg(target_os = "windows")]
    let show_startup_dialog = false;
    if startup_dialog_cancelled {
        println!("未选择文件；可拖拽图片到窗口，按 O 选择文件夹，按 I 选择单张图片。");
    }
    job += 1;
    if let Some(path) = initial_path {
        if path.is_dir() {
            reset_gallery(&mut renderer, &mut gallery_paths, &mut state);
            start_gallery_scan(tx.clone(), job, path, None);
        } else {
            let folder = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            reset_gallery(&mut renderer, &mut gallery_paths, &mut state);
            start_gallery_scan(tx.clone(), job, folder, Some(path));
        }
    } else {
        // 首次弹窗延后到事件循环开始后弹出；与快捷键 I 的调用环境一致，
        // 避免 Shell 文件夹视图在事件循环启动前进入“正在处理”。
    }
    // 兜底：确保事件循环至少渲染一帧，避免预渲染后窗口停留在未合成的画面。
    state.dirty = true;
    let mut pending_startup_dialog = show_startup_dialog;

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
                    if button != MouseButton::Left {
                        return;
                    }
                    if input_state != ElementState::Pressed {
                        dragging = false;
                        return;
                    }
                    match renderer.preview_hit_test(last_cursor.0, last_cursor.1) {
                        PreviewAction::Toggle => {
                            renderer.toggle_previews_visible();
                            state.dirty = true;
                        }
                        PreviewAction::Select(index) if index < gallery_paths.len() => {
                            renderer.set_active_preview(index);
                            load_path(&mut renderer, &mut state, &gallery_paths[index]);
                        }
                        PreviewAction::MainView => dragging = true,
                        PreviewAction::Select(_) => {}
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => match delta {
                    MouseScrollDelta::LineDelta(_, y) => state.zoom(y),
                    MouseScrollDelta::PixelDelta(position) => state.zoom(position.y as f32 / 100.0),
                },
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed {
                        handle_key(
                            &event,
                            &window,
                            &mut renderer,
                            &mut state,
                            &mut gallery_paths,
                            &tx,
                            &mut job,
                            elwt,
                        );
                    }
                }
                WindowEvent::DroppedFile(path) => {
                    job += 1;
                    reset_gallery(&mut renderer, &mut gallery_paths, &mut state);
                    if path.is_dir() {
                        start_gallery_scan(tx.clone(), job, path, None);
                    } else {
                        let folder = path
                            .parent()
                            .filter(|parent| !parent.as_os_str().is_empty())
                            .unwrap_or_else(|| Path::new("."))
                            .to_path_buf();
                        start_gallery_scan(tx.clone(), job, folder, Some(path));
                    }
                }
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
                if pending_startup_dialog {
                    pending_startup_dialog = false;
                    let picked = pick_image(window);
                    if let Some(path) = picked {
                        let folder = path
                            .parent()
                            .filter(|parent| !parent.as_os_str().is_empty())
                            .unwrap_or_else(|| Path::new("."))
                            .to_path_buf();
                        reset_gallery(&mut renderer, &mut gallery_paths, &mut state);
                        start_gallery_scan(tx.clone(), job, folder, Some(path));
                    } else {
                        println!("未选择文件；可拖拽图片到窗口，按 O 选择文件夹，按 I 选择单张图片。");
                    }
                }
                let mut processed = 0;
                // 每帧只处理少量消息，避免一次性上传大量缩略图纹理阻塞主视图交互。
                while processed < 8 {
                    match rx.try_recv() {
                        Ok(message) => {
                            handle_gallery_message(
                                message,
                                job,
                                &mut renderer,
                                &mut gallery_paths,
                                &mut state,
                            );
                            processed += 1;
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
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
    renderer: &mut Renderer<'_>,
    state: &mut ViewerState,
    gallery_paths: &mut Vec<PathBuf>,
    tx: &Sender<GalleryMessage>,
    job: &mut u64,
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
        PhysicalKey::Code(KeyCode::KeyP) | PhysicalKey::Code(KeyCode::Tab) => {
            renderer.toggle_previews_visible();
            state.dirty = true;
        }
        PhysicalKey::Code(KeyCode::KeyO) => {
            if let Some(folder) = pick_directory(window) {
                *job += 1;
                reset_gallery(renderer, gallery_paths, state);
                start_gallery_scan(tx.clone(), *job, folder, None);
            }
        }
        PhysicalKey::Code(KeyCode::KeyI) => {
            let picked = pick_image(window);
            if let Some(path) = picked {
                let folder = path
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                *job += 1;
                reset_gallery(renderer, gallery_paths, state);
                start_gallery_scan(tx.clone(), *job, folder, Some(path));
            }
        }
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
