fn main() {
    if let Err(error) = wgpu_panorama::desktop::run() {
        wgpu_panorama::desktop::show_error("启动失败", &error.to_string());
        std::process::exit(1);
    }
}
