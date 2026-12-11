mod gallery_ui;
mod wgpu;

pub use wgpu::{
    create_instance, CompareMode, GalleryMenuAction, GallerySort, PreviewAction, Renderer,
};

#[cfg(any(
    target_arch = "wasm32",
    all(
        not(target_arch = "wasm32"),
        not(target_os = "android"),
        not(target_os = "ios")
    )
))]
pub use wgpu::create_surface;

#[cfg(target_os = "android")]
pub use wgpu::create_surface_from_window;
