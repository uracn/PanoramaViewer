//! Panorama viewer shared library.
//!
//! `core` holds all platform-independent logic (decode, tonemap, spherical
//! sampling). The `desktop` and `web` modules are thin front ends.

pub mod core;

#[cfg(not(target_arch = "wasm32"))]
pub mod platform;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub mod desktop;

#[cfg(target_arch = "wasm32")]
pub mod web;
