//! Shush: real-time microphone noise cancellation for Windows.
//!
//! The binary (`main.rs`) is a thin egui front end; everything else lives here
//! so it can be unit- and integration-tested.

pub mod accent;
pub mod audio_processing;
pub mod dsp;
pub mod noise_reduction;
pub mod settings;
pub mod shared;
pub mod tray;
pub mod ui;
