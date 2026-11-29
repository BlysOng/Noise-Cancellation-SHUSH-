//! Noise suppression: RNNoise (via the `nnnoiseless` crate) plus the optional
//! "hard reduce" gate that silences anything RNNoise doesn't consider speech.

use nnnoiseless::DenoiseState;

/// RNNoise works on 480-sample frames: 10 ms at 48 kHz.
pub const FRAME_SIZE: usize = DenoiseState::FRAME_SIZE;

/// RNNoise expects samples in the 16-bit PCM range, not -1..1.
const PCM_SCALE: f32 = 32768.0;

// --------------------------------------------------------------------- gate

/// Fast attack, slower release, plus a hold time so word endings survive.
pub struct Gate {
    gain: f32,
    hold: u32,
}

const HOLD_FRAMES: u32 = 12; // 12 x 10 ms = 120 ms
const OPEN_STEP: f32 = 1.0 / 48.0; // ~1 ms to open at 48 kHz
const CLOSE_STEP: f32 = 1.0 / (48.0 * 30.0); // ~30 ms to close

impl Gate {
    pub fn new() -> Self {
        Self { gain: 1.0, hold: 0 }
    }

    pub fn process(&mut self, frame: &mut [f32], vad: f32, threshold: f32) {
        if vad >= threshold {
            self.hold = HOLD_FRAMES;
        } else if self.hold > 0 {
            self.hold -= 1;
        }
        let target = if self.hold > 0 { 1.0 } else { 0.0 };
        for s in frame.iter_mut() {
            if self.gain < target {
                self.gain = (self.gain + OPEN_STEP).min(target);
            } else if self.gain > target {
                self.gain = (self.gain - CLOSE_STEP).max(target);
            }
            *s *= self.gain;
        }
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------------ reducer

pub struct NoiseReducer {
    denoise: Box<DenoiseState<'static>>,
    gate: Gate,
    scratch_in: [f32; FRAME_SIZE],
    scratch_out: [f32; FRAME_SIZE],
}

impl NoiseReducer {
    pub fn new() -> Self {
        Self {
            denoise: DenoiseState::new(),
            gate: Gate::new(),
            scratch_in: [0.0; FRAME_SIZE],
            scratch_out: [0.0; FRAME_SIZE],
        }
    }

    /// Processes one frame in place (`FRAME_SIZE` samples, 48 kHz, range -1..1).
    ///
    /// * `suppress`  - false leaves the frame untouched (clean passthrough)
    /// * `hard_mode` - also gate out everything below `threshold` speech probability
    ///
    /// Returns RNNoise's speech probability for the frame (0..1).
    pub fn process(&mut self, frame: &mut [f32], suppress: bool, hard_mode: bool, threshold: f32) -> f32 {
        if !suppress {
            return 1.0;
        }
        debug_assert_eq!(frame.len(), FRAME_SIZE);
        for (dst, src) in self.scratch_in.iter_mut().zip(frame.iter()) {
            *dst = src * PCM_SCALE;
        }
        let vad = self.denoise.process_frame(&mut self.scratch_out[..], &self.scratch_in[..]);
        for (dst, src) in frame.iter_mut().zip(self.scratch_out.iter()) {
            *dst = src / PCM_SCALE;
        }
        if hard_mode {
            self.gate.process(frame, vad, threshold);
        }
        vad
    }
}

impl Default for NoiseReducer {
    fn default() -> Self {
        Self::new()
    }
}
