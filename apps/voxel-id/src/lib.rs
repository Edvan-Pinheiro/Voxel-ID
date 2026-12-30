//! Voxel-ID platform entry points shared as a library.
//!
//! | Platform | Entry point |
//! |---|---|
//! | Windows / Linux / macOS | `src/main.rs` (`eframe::run_native`) |
//! | iOS | `src/main.rs` as well — winit drives UIKit; bundled by `cargo xtask dist --target ios` |
//! | Web (WASM) | [`start`] — `#[wasm_bindgen(start)]`, mounted on `<canvas id="voxel_id_canvas">` |
//! | Android | `android_main` (cargo feature `android`, NativeActivity) |
//!
//! The editor itself lives in the `vxid-ui` crate; this crate only wires it to each platform.

#[cfg(not(target_arch = "wasm32"))]
pub mod crash;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::start;

#[cfg(all(target_os = "android", feature = "android"))]
mod android;

/// Window / document title used by every entry point.
pub const APP_TITLE: &str = "Voxel-ID";
