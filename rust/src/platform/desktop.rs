//! Windows / macOS / Linux / BSD native capabilities without `rfd` or `ureq`.

use std::error::Error;
use std::path::PathBuf;

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::*;
    use std::ffi::c_void;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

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

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    #[link(name = "urlmon")]
    extern "system" {
        fn URLDownloadToFileW(
            caller: *mut c_void,
            url: *const u16,
            file_name: *const u16,
            reserved: u32,
            callback: *mut c_void,
        ) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    pub fn pick_image_file() -> Option<PathBuf> {
        let mut file = vec![0u16; 32_768];
        // "All files" first so the default filter needs no dropdown.
        let filter = wide(
            "All (*.*)\0*.*\0JPEG (*.jpg;*.jpeg)\0*.jpg;*.jpeg\0PNG (*.png)\0*.png\0HDR (*.hdr)\0*.hdr\0EXR (*.exr)\0*.exr\0\0",
        );
        let title = wide("选择全景图（2:1 等距柱状 JPG / PNG / HDR / EXR）");

        let mut ofn: OpenFileNameW = unsafe { std::mem::zeroed() };
        ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
        ofn.filter = filter.as_ptr();
        ofn.filter_index = 1;
        ofn.file = file.as_mut_ptr();
        ofn.max_file = file.len() as u32;
        ofn.title = title.as_ptr();
        // OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_EXPLORER
        ofn.flags = 0x0000_0800 | 0x0000_1000 | 0x0008_0000;

        let ok = unsafe { GetOpenFileNameW(&mut ofn) } != 0;
        if !ok {
            return None;
        }
        let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
        let selected = String::from_utf16_lossy(&file[..len]);
        if selected.is_empty() {
            None
        } else {
            Some(PathBuf::from(selected))
        }
    }

    pub fn show_error(title: &str, message: &str) {
        let title = wide(title);
        let message = wide(message);
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                0x0000_0010, // MB_ICONERROR
            );
        }
    }

    pub fn download(url: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = std::env::temp_dir().join(format!(
            "panorama-viewer-{}-{}.tmp",
            std::process::id(),
            n
        ));
        let url_w = wide(url);
        let path_w = wide(&tmp.to_string_lossy());
        let hr = unsafe {
            URLDownloadToFileW(
                std::ptr::null_mut(),
                url_w.as_ptr(),
                path_w.as_ptr(),
                0,
                std::ptr::null_mut(),
            )
        };
        if hr != 0 {
            return Err(format!("URL 下载失败（HRESULT {hr:#x}）：{url}").into());
        }
        let bytes = fs::read(&tmp)?;
        let _ = fs::remove_file(&tmp);
        Ok(bytes)
    }
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::*;
    use std::process::Command;

    fn run(program: &str, args: &[&str]) -> Result<std::process::Output, Box<dyn Error>> {
        Ok(Command::new(program).args(args).output()?)
    }

    fn escape_applescript(text: &str) -> String {
        text.replace('\\', "\\\\").replace('"', "\\\"")
    }

    pub fn pick_image_file() -> Option<PathBuf> {
        let script = "POSIX path of (choose file with prompt \"选择全景图（JPG / PNG / HDR / EXR）\")";
        let output = run("osascript", &["-e", script]).ok()?;
        if !output.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }

    pub fn show_error(title: &str, message: &str) {
        let script = format!(
            "display dialog \"{} - {}\" buttons {{\"OK\"}} default button 1 with icon stop",
            escape_applescript(title),
            escape_applescript(message)
        );
        let _ = run("osascript", &["-e", &script]);
    }

    pub fn download(url: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let output = run("curl", &["-fsSL", "--max-time", "60", url])?;
        if !output.status.success() {
            return Err(format!("curl 下载失败：{url}").into());
        }
        Ok(output.stdout)
    }
}

#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "macos"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
mod unix_impl {
    use super::*;
    use std::process::Command;

    fn run(program: &str, args: &[String]) -> Result<std::process::Output, Box<dyn Error>> {
        Ok(Command::new(program).args(args).output()?)
    }

    pub fn pick_image_file() -> Option<PathBuf> {
        let title = "选择全景图（JPG / PNG / HDR / EXR）".to_string();
        let candidates: [(&str, Vec<String>); 3] = [
            (
                "zenity",
                vec![
                    "--file-selection".into(),
                    format!("--title={title}"),
                    "--file-filter=All | *".into(),
                    "--file-filter=Panorama | *.jpg *.jpeg *.png *.hdr *.exr".into(),
                ],
            ),
            ("kdialog", vec!["--getopenfilename".into(), ".".into(), "*.*".into()]),
            ("yad", vec!["--file-selection".into(), format!("--title={title}")]),
        ];
        for (program, args) in candidates {
            if let Ok(output) = run(program, &args) {
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if !path.is_empty() {
                        return Some(PathBuf::from(path));
                    }
                }
            }
        }
        None
    }

    pub fn show_error(title: &str, message: &str) {
        let text = format!("{title}: {message}");
        let _ = run("zenity", &[vec!["--error".into(), format!("--text={text}")]]);
        let _ = run("kdialog", &[vec!["--error".into(), text]]);
        let _ = run("xmessage", &[vec!["-center".into(), text]]);
    }

    pub fn download(url: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let args = vec![
            "-fsSL".to_string(),
            "--max-time".to_string(),
            "60".to_string(),
            url.to_string(),
        ];
        let output = run("curl", &args)?;
        if !output.status.success() {
            return Err(format!("curl 下载失败：{url}").into());
        }
        Ok(output.stdout)
    }
}

#[cfg(target_os = "windows")]
pub use windows_impl::{download, pick_image_file, show_error};
#[cfg(target_os = "macos")]
pub use macos_impl::{download, pick_image_file, show_error};
#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "macos"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub use unix_impl::{download, pick_image_file, show_error};
