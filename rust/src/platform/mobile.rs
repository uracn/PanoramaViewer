//! Android / iOS platform capabilities.
//!
//! The shared core stays identical; these thin adapters are filled in by the
//! mobile integration step. Keeping them behind the same interface means the
//! desktop and web front ends never depend on mobile SDKs.

use std::error::Error;
use std::path::PathBuf;

pub fn pick_image_file() -> Option<PathBuf> {
    eprintln!("[panorama-viewer] 移动端文件选择器待接入：请通过命令行参数或分享入口传入图片");
    None
}

pub fn show_error(title: &str, message: &str) {
    eprintln!("[panorama-viewer] {title}: {message}");
}

pub fn download(_url: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    Err("移动端 HTTP 下载待接入平台网络栈".into())
}
