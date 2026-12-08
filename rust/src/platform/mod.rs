//! Thin platform capability layer: file picker, error dialog and HTTP download.
//! Keeps heavyweight crates (`rfd`, `ureq`) out of the release binary while
//! preserving the same user-facing functionality on every target.

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
mod desktop;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub use desktop::*;

#[cfg(any(target_os = "android", target_os = "ios"))]
mod mobile;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub use mobile::*;
