//! Settings + meters shared between the UI thread and the audio worker.
//! Everything is a relaxed atomic so neither side ever blocks the other.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

pub struct Shared {
    // controls (UI writes, worker reads)
    pub suppress: AtomicBool,
    pub hard_mode: AtomicBool,
    pub vad_threshold: AtomicF32,
    pub in_gain_db: AtomicF32,
    pub out_gain_db: AtomicF32,
    pub eq_bass_db: AtomicF32,
    pub eq_mid_db: AtomicF32,
    pub eq_treble_db: AtomicF32,
    pub monitor_on: AtomicBool,
    pub monitor_vol: AtomicF32,
    pub accent_on: AtomicBool,
    // meters (worker writes, UI reads)
    pub in_level: AtomicF32,
    pub out_level: AtomicF32,
    pub voice_prob: AtomicF32,
    pub accent_state: AtomicU8, // 0 off, 1 sidecar offline, 2 buffering, 3 active
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            suppress: AtomicBool::new(true),
            hard_mode: AtomicBool::new(false),
            vad_threshold: AtomicF32::new(0.5),
            in_gain_db: AtomicF32::new(0.0),
            out_gain_db: AtomicF32::new(0.0),
            eq_bass_db: AtomicF32::new(0.0),
            eq_mid_db: AtomicF32::new(0.0),
            eq_treble_db: AtomicF32::new(0.0),
            monitor_on: AtomicBool::new(false),
            monitor_vol: AtomicF32::new(0.8),
            accent_on: AtomicBool::new(false),
            in_level: AtomicF32::new(0.0),
            out_level: AtomicF32::new(0.0),
            voice_prob: AtomicF32::new(0.0),
            accent_state: AtomicU8::new(0),
        }
    }
}
