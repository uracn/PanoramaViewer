use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use winit::{
    event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Icon, Theme, WindowBuilder},
};

use crate::core::{
    decode::{decode_rgba, RgbaImageData},
    state::{ViewMode, ViewerState},
};
use crate::renderer::{
    create_instance, create_surface, CompareMode, GalleryMenuAction, GallerySort, PreviewAction,
    Renderer,
};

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

fn decode_main(path: &Path) -> Result<RgbaImageData, String> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("panorama");
    let bytes = std::fs::read(path).map_err(|error| format!("读取文件失败：{error}"))?;
    decode_rgba(&bytes, name)
}

fn cache_main(cache: &MainCache, path: PathBuf, image: RgbaImageData) {
    if let Ok(mut entries) = cache.lock() {
        if let Some(index) = entries.iter().position(|entry| entry.path == path) {
            entries.remove(index);
        }
        entries.push(MainCacheEntry { path, image });
        while entries.len() > MAIN_CACHE_LIMIT {
            entries.remove(0);
        }
    }
}

/// 从缓存展示主图；缓存未命中时返回 false，由调用方发起后台解码。
fn show_cached(
    renderer: &mut Renderer<'_>,
    state: &mut ViewerState,
    path: &Path,
    cache: &MainCache,
    overrides: &HashMap<PathBuf, ViewMode>,
) -> bool {
    let image = {
        let entries = match cache.lock() {
            Ok(entries) => entries,
            Err(_) => return false,
        };
        match entries.iter().find(|entry| entry.path == path) {
            Some(entry) => entry.image.clone(),
            None => return false,
        }
    };
    show_image(renderer, state, path, &image, overrides)
}

fn show_image(
    renderer: &mut Renderer<'_>,
    state: &mut ViewerState,
    path: &Path,
    image: &RgbaImageData,
    overrides: &HashMap<PathBuf, ViewMode>,
) -> bool {
    let (width, height) = (image.width, image.height);
    let mode = overrides
        .get(path)
        .copied()
        .unwrap_or_else(|| ViewMode::for_aspect(width, height));
    if let Err(error) = renderer.upload_rgba(&image.pixels, width, height) {
        eprintln!("上传纹理失败：{error}");
        return false;
    }
    state.set_mode(mode);
    state.reset_view_transform();
    state.dirty = true;
    let name = entry_name(path);
    println!("已加载：{} ({}x{}) · {}", name, width, height, mode_label(mode));
    true
}

fn request_main(
    tx: Sender<GalleryMessage>,
    current_job: Arc<AtomicU64>,
    job: u64,
    request: u64,
    path: PathBuf,
    cache: MainCache,
    reveal: bool,
) {
    std::thread::spawn(move || {
        if current_job.load(Ordering::Relaxed) != job {
            return;
        }
        match decode_main(&path) {
            Ok(image) => {
                cache_main(&cache, path.clone(), image);
                let _ = tx.send(GalleryMessage::MainImage {
                    job,
                    path,
                    reveal,
                    request,
                });
            }
            Err(error) => eprintln!("解码失败：{}：{}", entry_name(&path), error),
        }
    });
}

/// 设置对比目标：命中缓存直接上传，否则后台解码。
fn start_compare(
    path: PathBuf,
    tx: &Sender<GalleryMessage>,
    current_job: &Arc<AtomicU64>,
    job: u64,
    cache: &MainCache,
    renderer: &mut Renderer<'_>,
) {
    let image = cache
        .lock()
        .ok()
        .and_then(|entries| entries.iter().find(|entry| entry.path == path).cloned());
    if let Some(entry) = image {
        if let Err(error) = renderer.upload_compare_rgba(
            &entry.image.pixels,
            entry.image.width,
            entry.image.height,
        ) {
            eprintln!("上传对比图失败：{error}");
        }
        return;
    }
    let tx = tx.clone();
    let current_job = current_job.clone();
    let cache = cache.clone();
    std::thread::spawn(move || {
        if current_job.load(Ordering::Relaxed) != job {
            return;
        }
        match decode_main(&path) {
            Ok(image) => {
                cache_main(&cache, path.clone(), image);
                let _ = tx.send(GalleryMessage::CompareImage { job, path });
            }
            Err(error) => eprintln!("对比图解码失败：{}：{}", entry_name(&path), error),
        }
    });
}

/// 删除图库条目：移入回收站并重排槽位，不重新扫描整个文件夹。
#[allow(clippy::too_many_arguments)]
fn delete_gallery_entry(
    index: usize,
    tx: &Sender<GalleryMessage>,
    current_job: &Arc<AtomicU64>,
    job: u64,
    next_request: u64,
    renderer: &mut Renderer<'_>,
    entries: &mut Vec<GalleryEntry>,
    state: &mut ViewerState,
    sort: GallerySort,
    mode_overrides: &HashMap<PathBuf, ViewMode>,
    main_cache: &MainCache,
    thumb_cache: &ThumbCache,
) {
    let Some(entry) = entries.get(index).cloned() else { return };
    if let Err(error) = delete_to_recycle_bin(&entry.path) {
        eprintln!("删除失败：{}：{}", entry_name(&entry.path), error);
        return;
    }
    println!("已移入回收站：{}", entry_name(&entry.path));

    let active_path = entries
        .get(renderer.active_preview())
        .map(|item| item.path.clone());
    let was_active = active_path.as_ref() == Some(&entry.path);
    let compare_path = if renderer.compare_active() {
        active_path.clone()
    } else {
        None
    };
    entries.remove(index);
    if let Ok(mut cache) = thumb_cache.lock() {
        cache.remove(&entry.path);
    }
    if let Ok(mut cache) = main_cache.lock() {
        cache.retain(|item| item.path != entry.path);
    }

    let sorted = sorted_indices(entries, sort);
    let order: Vec<usize> = sorted
        .iter()
        .map(|&new_index| if new_index < index { new_index } else { new_index + 1 })
        .collect();
    let new_active = active_path
        .as_ref()
        .filter(|path| **path != entry.path)
        .and_then(|path| sorted.iter().position(|&i| entries[i].path == *path))
        .unwrap_or_else(|| if sorted.is_empty() { 0 } else { index.min(sorted.len() - 1) });
    renderer.reorder_previews(&order);
    renderer.set_active_preview(new_active);
    if compare_path.as_ref() == Some(&entry.path) {
        renderer.clear_compare();
    }

    if was_active {
        if let Some(next) = entries.get(new_active).cloned() {
            if !show_cached(renderer, state, &next.path, main_cache, mode_overrides) {
                request_main(
                    tx.clone(),
                    current_job.clone(),
                    job,
                    next_request,
                    next.path,
                    main_cache.clone(),
                    true,
                );
            }
        }
    }
    state.dirty = true;
}

fn mode_label(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Panorama => "全景",
        ViewMode::Photo => "照片",
    }
}

/// 将文件移入系统回收站（Windows），其他平台直接删除。
fn delete_to_recycle_bin(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Foundation::BOOL;
        use windows::Win32::UI::Shell::{
            SHFileOperationW, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
            FOF_SILENT, SHFILEOPSTRUCTW,
        };
        use windows::core::PCWSTR;

        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        wide.push(0);
        let flags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16;
        let mut op = SHFILEOPSTRUCTW {
            hwnd: Default::default(),
            wFunc: FO_DELETE,
            pFrom: PCWSTR(wide.as_ptr()),
            pTo: PCWSTR::null(),
            fFlags: flags,
            fAnyOperationsAborted: BOOL(0),
            hNameMappings: Default::default(),
            lpszProgressTitle: PCWSTR::null(),
        };
        let result = unsafe { SHFileOperationW(&mut op) };
        if result != 0 || op.fAnyOperationsAborted.as_bool() {
            return Err(format!("回收站操作失败（代码 {result}）"));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::remove_file(path).map_err(|error| format!("删除失败：{error}"))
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

#[derive(Clone)]
struct GalleryEntry {
    path: PathBuf,
    modified: Option<SystemTime>,
}

#[derive(Clone)]
struct MainCacheEntry {
    path: PathBuf,
    image: RgbaImageData,
}

type MainCache = Arc<Mutex<Vec<MainCacheEntry>>>;
type ThumbData = Arc<(Vec<u8>, u32, u32)>;
type ThumbCache = Arc<Mutex<HashMap<PathBuf, ThumbData>>>;

const THUMB_CACHE_LIMIT: usize = 1024;
const VISIBLE_HINT: usize = 32;
const MAIN_CACHE_LIMIT: usize = 6;
const STARTUP_REQUEST: u64 = u64::MAX;

enum GalleryMessage {
    Begin {
        job: u64,
        files: Vec<GalleryEntry>,
        active_index: usize,
    },
    MainImage {
        job: u64,
        path: PathBuf,
        /// true 表示应切换到该图；预取为 false，仅通知缓存就绪。
        reveal: bool,
        /// 点击请求的序号，用于丢弃过期请求。
        request: u64,
    },
    Thumbnail {
        job: u64,
        index: usize,
        data: ThumbData,
    },
    CompareImage {
        job: u64,
        path: PathBuf,
    },
    Reorder {
        job: u64,
        sort: GallerySort,
        order: Vec<usize>,
        active_index: usize,
    },
    Done {
        job: u64,
        count: usize,
    },
}

fn entry_name(path: &Path) -> String {
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn sorted_indices(entries: &[GalleryEntry], sort: GallerySort) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..entries.len()).collect();
    match sort {
        GallerySort::Name => indices.sort_by(|&a, &b| {
            entry_name(&entries[a].path).cmp(&entry_name(&entries[b].path))
        }),
        GallerySort::Time => indices.sort_by(|&a, &b| {
            entries[b]
                .modified
                .cmp(&entries[a].modified)
                .then_with(|| entry_name(&entries[a].path).cmp(&entry_name(&entries[b].path)))
        }),
    }
    indices
}

fn reset_gallery(renderer: &mut Renderer<'_>, entries: &mut Vec<GalleryEntry>, state: &mut ViewerState) {
    renderer.clear_previews();
    renderer.clear_compare();
    entries.clear();
    state.dirty = true;
}

fn begin_scan(
    tx: &Sender<GalleryMessage>,
    current_job: &Arc<AtomicU64>,
    job: u64,
    root: PathBuf,
    active_path: Option<PathBuf>,
    sort: GallerySort,
    thumb_cache: ThumbCache,
    main_cache: MainCache,
) {
    current_job.store(job, Ordering::Relaxed);
    start_gallery_scan(
        tx.clone(),
        job,
        root,
        active_path,
        sort,
        current_job.clone(),
        thumb_cache,
        main_cache,
    );
}

fn start_gallery_scan(
    tx: Sender<GalleryMessage>,
    job: u64,
    root: PathBuf,
    active_path: Option<PathBuf>,
    sort: GallerySort,
    current_job: Arc<AtomicU64>,
    cache: ThumbCache,
    main_cache: MainCache,
) {
    std::thread::spawn(move || {
        let mut files: Vec<GalleryEntry> = if root.is_dir() {
            match std::fs::read_dir(&root) {
                Ok(entries) => entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.is_file() && is_supported_image(path))
                    .map(|path| GalleryEntry {
                        modified: std::fs::metadata(&path).ok().and_then(|meta| meta.modified().ok()),
                        path,
                    })
                    .collect(),
                Err(error) => {
                    eprintln!("读取文件夹失败：{error}");
                    let _ = tx.send(GalleryMessage::Done { job, count: 0 });
                    return;
                }
            }
        } else if is_supported_image(&root) {
            vec![GalleryEntry {
                modified: std::fs::metadata(&root).ok().and_then(|meta| meta.modified().ok()),
                path: root.clone(),
            }]
        } else {
            Vec::new()
        };
        files = sorted_indices(&files, sort)
            .into_iter()
            .filter_map(|index| files.get(index).cloned())
            .collect();

        if files.is_empty() {
            println!("文件夹中没有支持的图片：{}", root.display());
            let _ = tx.send(GalleryMessage::Done { job, count: 0 });
            return;
        }

        let active_index = active_path
            .as_ref()
            .and_then(|active| files.iter().position(|entry| entry.path == *active))
            .unwrap_or(0);
        let _ = tx.send(GalleryMessage::Begin {
            job,
            files: files.clone(),
            active_index,
        });

        if current_job.load(Ordering::Relaxed) != job {
            return;
        }
        // 主图解码放入独立后台线程，避免阻塞扫描与主线程响应。
        request_main(
            tx.clone(),
            current_job.clone(),
            job,
            STARTUP_REQUEST,
            files[active_index].path.clone(),
            main_cache.clone(),
            true,
        );

        let mut thumb_order: Vec<usize> = (0..files.len()).collect();
        thumb_order.sort_by_key(|&index| {
            if index == active_index {
                0
            } else if index < VISIBLE_HINT {
                1
            } else {
                2
            }
        });
        for index in thumb_order {
            if current_job.load(Ordering::Relaxed) != job {
                return;
            }
            let path = &files[index].path;
            let data = match cache.lock().ok().and_then(|guard| guard.get(path).cloned()) {
                Some(data) => data,
                None => {
                    let (pixels, width, height) = decode_thumbnail(path, 128, 88);
                    let data: ThumbData = Arc::new((pixels, width, height));
                    if let Ok(mut guard) = cache.lock() {
                        if guard.len() >= THUMB_CACHE_LIMIT {
                            guard.clear();
                        }
                        guard.insert(path.clone(), data.clone());
                    }
                    data
                }
            };
            let _ = tx.send(GalleryMessage::Thumbnail { job, index, data });
        }
        let _ = tx.send(GalleryMessage::Done { job, count: files.len() });

        // 缩略图就绪后，后台预取活动项相邻图片，使连续切换命中缓存。
        for offset in [-2_i64, -1, 1, 2] {
            if current_job.load(Ordering::Relaxed) != job {
                return;
            }
            let index = active_index as i64 + offset;
            if index < 0 || index as usize >= files.len() {
                continue;
            }
            let path = files[index as usize].path.clone();
            let already_cached = main_cache
                .lock()
                .ok()
                .map(|entries| entries.iter().any(|entry| entry.path == path))
                .unwrap_or(false);
            if !already_cached {
                request_main(tx.clone(), current_job.clone(), job, 0, path, main_cache.clone(), false);
            }
        }
    });
}

fn handle_gallery_message(
    message: GalleryMessage,
    current_job: u64,
    active_request: u64,
    renderer: &mut Renderer<'_>,
    entries: &mut Vec<GalleryEntry>,
    state: &mut ViewerState,
    main_cache: &MainCache,
    overrides: &HashMap<PathBuf, ViewMode>,
) {
    match message {
        GalleryMessage::Begin { job, files, active_index } if job == current_job => {
            renderer.set_preview_count(files.len());
            *entries = files;
            renderer.set_previews_visible(true);
            renderer.set_active_preview(active_index);
            state.dirty = true;
            println!("正在读取 {} 张图片…", entries.len());
        }
        GalleryMessage::MainImage { job, path, reveal, request } if job == current_job => {
            let fresh = request == active_request
                || (request == STARTUP_REQUEST && active_request == 0);
            if reveal && fresh {
                show_cached(renderer, state, &path, main_cache, overrides);
            }
        }
        GalleryMessage::Thumbnail { job, index, data } if job == current_job => {
            if index < entries.len() {
                if let Err(error) = renderer.replace_preview(index, &data.0, data.1, data.2) {
                    eprintln!("上传缩略图失败：{error}");
                }
                state.dirty = true;
            }
        }
        GalleryMessage::CompareImage { job, path } if job == current_job => {
            if let Some(entry) = main_cache
                .lock()
                .ok()
                .and_then(|entries| entries.iter().find(|entry| entry.path == path).cloned())
            {
                if let Err(error) = renderer.upload_compare_rgba(
                    &entry.image.pixels,
                    entry.image.width,
                    entry.image.height,
                ) {
                    eprintln!("上传对比图失败：{error}");
                }
                state.dirty = true;
            }
        }
        GalleryMessage::Reorder { job, sort, order, active_index } if job == current_job => {
            renderer.set_sort(sort);
            renderer.reorder_previews(&order);
            renderer.set_active_preview(active_index);
            let old = std::mem::take(entries);
            *entries = order.iter().filter_map(|&index| old.get(index).cloned()).collect();
            state.dirty = true;
            println!("画廊已按{}排序", match sort {
                GallerySort::Name => "名称",
                GallerySort::Time => "时间",
            });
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
    let mut gallery_entries: Vec<GalleryEntry> = Vec::new();
    let mut job: u64 = 0;
    let current_job = Arc::new(AtomicU64::new(0));
    let thumb_cache: ThumbCache = Arc::new(Mutex::new(HashMap::new()));
    let main_cache: MainCache = Arc::new(Mutex::new(Vec::new()));
    let mut active_request: u64 = 0;
    let mut mode_overrides: HashMap<PathBuf, ViewMode> = HashMap::new();
    let mut gallery_sort = GallerySort::Name;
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
            reset_gallery(&mut renderer, &mut gallery_entries, &mut state);
            begin_scan(&tx, &current_job, job, path, None, gallery_sort, thumb_cache.clone(), main_cache.clone());
        } else {
            let folder = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            reset_gallery(&mut renderer, &mut gallery_entries, &mut state);
            begin_scan(&tx, &current_job, job, folder, Some(path), gallery_sort, thumb_cache.clone(), main_cache.clone());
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
                    } else if renderer.menu_visible() {
                        let hover = renderer.menu_hit_test(current.0, current.1);
                        renderer.set_menu_hover(hover);
                        state.dirty = true;
                    }
                    last_cursor = current;
                }
                WindowEvent::MouseInput { button, state: input_state, .. } => {
                    if input_state != ElementState::Pressed {
                        dragging = false;
                        return;
                    }
                    if button == MouseButton::Right {
                        match renderer.preview_hit_test(last_cursor.0, last_cursor.1) {
                            PreviewAction::Select(index) => {
                                renderer.open_menu(index, last_cursor.0, last_cursor.1);
                                state.dirty = true;
                            }
                            _ => renderer.close_menu(),
                        }
                        return;
                    }
                    if button != MouseButton::Left {
                        return;
                    }
                    let menu_action = renderer.menu_hit_test(last_cursor.0, last_cursor.1);
                    if menu_action != GalleryMenuAction::None {
                        let target = renderer.menu_target();
                        renderer.close_menu();
                        match menu_action {
                            GalleryMenuAction::Delete => {
                                if target < gallery_entries.len() {
                                    active_request = active_request.wrapping_add(1);
                                    delete_gallery_entry(
                                        target,
                                        &tx,
                                        &current_job,
                                        job,
                                        active_request,
                                        &mut renderer,
                                        &mut gallery_entries,
                                        &mut state,
                                        gallery_sort,
                                        &mode_overrides,
                                        &main_cache,
                                        &thumb_cache,
                                    );
                                }
                            }
                            GalleryMenuAction::Compare => {
                                if target < gallery_entries.len() {
                                    if !renderer.compare_mode().is_on() {
                                        renderer.set_compare_mode(CompareMode::Split);
                                    }
                                    start_compare(
                                        gallery_entries[target].path.clone(),
                                        &tx,
                                        &current_job,
                                        job,
                                        &main_cache,
                                        &mut renderer,
                                    );
                                }
                            }
                            GalleryMenuAction::None => {}
                        }
                        state.dirty = true;
                        return;
                    }
                    if renderer.menu_visible() {
                        renderer.close_menu();
                        state.dirty = true;
                        return;
                    }
                    match renderer.preview_hit_test(last_cursor.0, last_cursor.1) {
                        PreviewAction::Toggle => {
                            renderer.toggle_previews_visible();
                            state.dirty = true;
                        }
                        PreviewAction::ToggleSort => {
                            let next = match renderer.sort() {
                                GallerySort::Name => GallerySort::Time,
                                GallerySort::Time => GallerySort::Name,
                            };
                            let active_path = gallery_entries
                                .get(renderer.active_preview())
                                .map(|entry| entry.path.clone());
                            let order = sorted_indices(&gallery_entries, next);
                            let new_active = active_path
                                .as_ref()
                                .and_then(|path| {
                                    order.iter().position(|&index| gallery_entries[index].path == *path)
                                })
                                .unwrap_or(0);
                            gallery_sort = next;
                            let _ = tx.send(GalleryMessage::Reorder {
                                job,
                                sort: next,
                                order,
                                active_index: new_active,
                            });
                            state.dirty = true;
                        }
                        PreviewAction::ToggleMode => {
                            if let Some(entry) = gallery_entries.get(renderer.active_preview()) {
                                let next = match state.mode {
                                    ViewMode::Panorama => ViewMode::Photo,
                                    ViewMode::Photo => ViewMode::Panorama,
                                };
                                mode_overrides.insert(entry.path.clone(), next);
                                state.set_mode(next);
                                state.dirty = true;
                            }
                        }
                        PreviewAction::ToggleCompare => {
                            let mode = renderer.cycle_compare_mode();
                            if mode.is_on() && !renderer.compare_active() {
                                if let Some(path) = gallery_entries
                                    .get(renderer.active_preview())
                                    .map(|entry| entry.path.clone())
                                {
                                    start_compare(path, &tx, &current_job, job, &main_cache, &mut renderer);
                                }
                            }
                            state.dirty = true;
                        }
                        PreviewAction::ScrollLeft => {
                            renderer.scroll_previews(-1);
                            state.dirty = true;
                        }
                        PreviewAction::ScrollRight => {
                            renderer.scroll_previews(1);
                            state.dirty = true;
                        }
                        PreviewAction::Select(index) if index < gallery_entries.len() => {
                            renderer.set_active_preview(index);
                            renderer.ensure_preview_visible(index);
                            let path = gallery_entries[index].path.clone();
                            active_request = active_request.wrapping_add(1);
                            if !show_cached(&mut renderer, &mut state, &path, &main_cache, &mode_overrides) {
                                request_main(
                                    tx.clone(),
                                    current_job.clone(),
                                    job,
                                    active_request,
                                    path,
                                    main_cache.clone(),
                                    true,
                                );
                            }
                        }
                        PreviewAction::MainView => dragging = true,
                        PreviewAction::ContextMenu(index) => {
                            renderer.open_menu(index, last_cursor.0, last_cursor.1);
                            state.dirty = true;
                        }
                        PreviewAction::Select(_) => {}
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    if renderer.is_in_preview_bar(last_cursor.1) {
                        let steps = match delta {
                            MouseScrollDelta::LineDelta(_, y) => y.round() as i32,
                            MouseScrollDelta::PixelDelta(position) => {
                                (position.y as f32 / 120.0).round() as i32
                            }
                        };
                        renderer.scroll_previews(steps);
                    } else {
                        match delta {
                            MouseScrollDelta::LineDelta(_, y) => state.zoom(y),
                            MouseScrollDelta::PixelDelta(position) => {
                                state.zoom(position.y as f32 / 100.0)
                            }
                        }
                    }
                    state.dirty = true;
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed {
                        handle_key(
                            &event,
                            &window,
                            &mut renderer,
                            &mut state,
                            &mut gallery_entries,
                            &tx,
                            &mut job,
                            elwt,
                            gallery_sort,
                            &current_job,
                            &                            thumb_cache,
                        &main_cache,
                        );
                    }
                }
                WindowEvent::DroppedFile(path) => {
                    job += 1;
                    reset_gallery(&mut renderer, &mut gallery_entries, &mut state);
                    if path.is_dir() {
                        begin_scan(&tx, &current_job, job, path, None, gallery_sort, thumb_cache.clone(), main_cache.clone());
                    } else {
                        let folder = path
                            .parent()
                            .filter(|parent| !parent.as_os_str().is_empty())
                            .unwrap_or_else(|| Path::new("."))
                            .to_path_buf();
                        begin_scan(&tx, &current_job, job, folder, Some(path), gallery_sort, thumb_cache.clone(), main_cache.clone());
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
                        reset_gallery(&mut renderer, &mut gallery_entries, &mut state);
                        begin_scan(&tx, &current_job, job, folder, Some(path), gallery_sort, thumb_cache.clone(), main_cache.clone());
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
                                active_request,
                                &mut renderer,
                                &mut gallery_entries,
                                &mut state,
                                &main_cache,
                                &mode_overrides,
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
    gallery_entries: &mut Vec<GalleryEntry>,
    tx: &Sender<GalleryMessage>,
    job: &mut u64,
    elwt: &EventLoopWindowTarget<()>,
    sort: GallerySort,
    current_job: &Arc<AtomicU64>,
    thumb_cache: &ThumbCache,
    main_cache: &MainCache,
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
                reset_gallery(renderer, gallery_entries, state);
                begin_scan(tx, current_job, *job, folder, None, sort, thumb_cache.clone(), main_cache.clone());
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
                reset_gallery(renderer, gallery_entries, state);
                begin_scan(tx, current_job, *job, folder, Some(path), sort, thumb_cache.clone(), main_cache.clone());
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
        PhysicalKey::Code(KeyCode::Escape) => {
            if renderer.menu_visible() {
                renderer.close_menu();
                state.dirty = true;
            } else {
                elwt.exit();
            }
        }
        _ => {}
    }
}
