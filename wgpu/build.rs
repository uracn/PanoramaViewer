fn main() {
    // 仅在 Windows 上把 icon.ico 嵌入 exe（资源管理器/任务栏/标题栏图标）。
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("icon.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=embed icon failed: {e}");
        }
    }
}
