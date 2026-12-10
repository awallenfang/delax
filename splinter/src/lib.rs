//! Connection layer between a nice-plug plugin and its Slint editor UI.
//!
//! Everything in here is plugin-agnostic: window plumbing, the baseview/Slint
//! bridge, the host-to-UI parameter bindings, and the lock-free frame
//! transport that carries meters and spectrum data off the audio thread.
//!
//! A plugin supplies the UI itself (`.slint` markup plus `include_modules!()`)
//! and implements [`plug::host::SlintHost`], then hands
//! [`plug::editor::SlintEditor`] to nice-plug. Slint globals cannot cross a
//! crate boundary, so the handful of `ParamBus` callback registrations stay in
//! the plugin -- see `revvex::slint_ui` for the shape.

pub mod baseview;
pub mod data;
pub mod editor;
pub mod gpu;
pub mod plug;
pub mod slint;

/// Re-exported so downstream plugins can name the audio-thread frame producer
/// without depending on `triple-buffer` directly.
pub use triple_buffer;
