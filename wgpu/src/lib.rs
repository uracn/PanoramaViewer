pub mod core;
pub mod renderer;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
#[path = "platform/desktop.rs"]
pub mod desktop;

#[cfg(target_os = "android")]
#[path = "platform/android.rs"]
pub mod android;

#[cfg(target_os = "ios")]
#[path = "platform/ios.rs"]
pub mod ios;

#[cfg(target_arch = "wasm32")]
#[path = "platform/web.rs"]
pub mod web;
