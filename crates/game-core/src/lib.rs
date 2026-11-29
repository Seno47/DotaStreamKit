//! Dota game rules shared by the native application and WebAssembly clients.
#![forbid(unsafe_code)]

mod activity;
pub mod automation;
#[cfg(all(target_arch = "wasm32", feature = "js-api"))]
mod bindings;
pub mod config;
pub mod draft;
mod events;
pub mod gsi;
pub mod heroes;
pub mod intel;
mod json;
pub mod legacy_geometry;
pub mod ocr;
pub mod players;
pub mod prediction;
mod prediction_settings;
pub mod protection;
pub mod rank;
pub mod roster;
pub mod stats;
pub mod stream_settings;
pub mod summary;
pub mod template;
