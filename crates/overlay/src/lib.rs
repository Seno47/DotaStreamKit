//! OBS browser-source rendering and reference-space geometry.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod browser;
pub mod layout;
