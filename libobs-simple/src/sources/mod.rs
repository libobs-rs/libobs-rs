//!
//! A library for creating OBS sources without having to figure out what properties are used by sources.
//!
//! This crate provides convenient builders for OBS sources across different platforms:
//! - **Windows**: Window capture, monitor capture, game capture
//! - **Linux**: X11 screen capture, XComposite window capture, V4L2 camera, ALSA/PulseAudio/JACK audio, PipeWire
//! - **macOS**: ScreenCaptureKit-backed display, window, and application capture
//!
//! You can find examples [here](https://github.com/libobs-rs/libobs-rs/tree/main/examples).

// The Windows sources depend on Windows-only crates and libobs bindings, so they can only be
// documented when targeting Windows (as docs.rs does).
#[cfg(windows)]
#[cfg_attr(docsrs, doc(cfg(windows)))]
pub mod windows;

#[cfg(any(target_os = "linux", all(doc, not(doctest))))]
#[cfg_attr(docsrs, doc(cfg(target_os = "linux")))]
pub mod linux;

#[cfg(any(target_os = "macos", test, doc))]
#[cfg_attr(docsrs, doc(cfg(target_os = "macos")))]
pub mod macos;

mod either;
mod macro_helper;

pub use either::*;
pub use libobs_wrapper::{data::ObsObjectUpdater, sources::ObsSourceBuilder};
