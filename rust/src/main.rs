//! Native entry point (Windows / macOS / Linux).
//! The wasm target ignores this binary and uses src/web.rs instead.

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Err(err) = panorama_viewer::desktop::run() {
            let msg = format!("启动失败：{err}");
            eprintln!("[panorama-viewer] {msg}");
            panorama_viewer::platform::show_error("Panorama Viewer", &msg);
        }
    }
}
