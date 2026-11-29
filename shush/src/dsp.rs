//! Small, dependency-free DSP blocks: resampler, biquad filters, 3-band EQ.

use std::f32::consts::PI;

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

// ---------------------------------------------------------------- resampler

/// Streaming linear-interpolation resampler (mono).
/// Plenty for speech; swap for a polyphase/sinc resampler if you want
/// audiophile quality.
pub struct Resampler {
    step: f64,
    pos: f64,
    hist: Vec<f32>,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            step: in_rate as f64 / out_rate as f64,
            pos: 0.0,
            hist: vec![0.0],
        }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        self.hist.extend_from_slice(input);
        while self.pos + 1.0 < self.hist.len() as f64 {
            let i = self.pos.floor() as usize;
            let frac = (self.pos - i as f64) as f32;
            out.push(self.hist[i] * (1.0 - frac) + self.hist[i + 1] * frac);
            self.pos += self.step;
        }
        let consumed = self.pos.floor() as usize;
        self.hist.drain(..consumed);
        self.pos -= consumed as f64;
    }
}

// ------------------------------------------------------------------- biquad

/// RBJ cookbook biquad, transposed direct form II.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn identity() -> Self {
        Self { b0: 1.0, ..Default::default() }
    }

    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    pub fn low_shelf(&mut self, fs: f32, f0: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f0 / fs;
        let (sn, cs) = (w.sin(), w.cos());
        let beta = 2.0 * a.sqrt() * (sn / 2.0 * 2f32.sqrt()); // shelf slope S = 1
        self.set(
            a * ((a + 1.0) - (a - 1.0) * cs + beta),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
            a * ((a + 1.0) - (a - 1.0) * cs - beta),
            (a + 1.0) + (a - 1.0) * cs + beta,
            -2.0 * ((a - 1.0) + (a + 1.0) * cs),
            (a + 1.0) + (a - 1.0) * cs - beta,
        );
    }

    pub fn high_shelf(&mut self, fs: f32, f0: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f0 / fs;
        let (sn, cs) = (w.sin(), w.cos());
        let beta = 2.0 * a.sqrt() * (sn / 2.0 * 2f32.sqrt());
        self.set(
            a * ((a + 1.0) + (a - 1.0) * cs + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
            a * ((a + 1.0) + (a - 1.0) * cs - beta),
            (a + 1.0) - (a - 1.0) * cs + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * cs),
            (a + 1.0) - (a - 1.0) * cs - beta,
        );
    }

    pub fn peaking(&mut self, fs: f32, f0: f32, q: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f0 / fs;
        let (sn, cs) = (w.sin(), w.cos());
        let alpha = sn / (2.0 * q);
        self.set(
            1.0 + alpha * a,
            -2.0 * cs,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cs,
            1.0 - alpha / a,
        );
    }

    pub fn low_pass(&mut self, fs: f32, f0: f32, q: f32) {
        let w = 2.0 * PI * f0 / fs;
        let (sn, cs) = (w.sin(), w.cos());
        let alpha = sn / (2.0 * q);
        self.set(
            (1.0 - cs) / 2.0,
            1.0 - cs,
            (1.0 - cs) / 2.0,
            1.0 + alpha,
            -2.0 * cs,
            1.0 - alpha,
        );
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Bass (200 Hz shelf) / Mid (1 kHz bell) / Treble (4 kHz shelf).
pub struct Equalizer {
    fs: f32,
    low: Biquad,
    mid: Biquad,
    high: Biquad,
    last: [f32; 3],
}

impl Equalizer {
    pub fn new(fs: f32) -> Self {
        Self {
            fs,
            low: Biquad::identity(),
            mid: Biquad::identity(),
            high: Biquad::identity(),
            last: [f32::NAN; 3], // NaN != anything, forces the first update
        }
    }

    pub fn set_gains(&mut self, bass_db: f32, mid_db: f32, treble_db: f32) {
        let g = [bass_db, mid_db, treble_db];
        if g == self.last {
            return;
        }
        self.low.low_shelf(self.fs, 200.0, bass_db);
        self.mid.peaking(self.fs, 1000.0, 0.8, mid_db);
        self.high.high_shelf(self.fs, 4000.0, treble_db);
        self.last = g;
    }

    pub fn process(&mut self, frame: &mut [f32]) {
        for s in frame.iter_mut() {
            *s = self.high.process(self.mid.process(self.low.process(*s)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_length_tracks_ratio() {
        let mut r = Resampler::new(44_100, 48_000);
        let mut out = Vec::new();
        let input = vec![0.5f32; 44_100];
        r.process(&input, &mut out);
        assert!((out.len() as i32 - 48_000).abs() < 4, "got {}", out.len());
    }

    #[test]
    fn low_shelf_boosts_dc() {
        let mut b = Biquad::identity();
        b.low_shelf(48_000.0, 200.0, 6.0);
        let mut y = 0.0;
        for _ in 0..20_000 {
            y = b.process(1.0);
        }
        assert!((y - db_to_lin(6.0)).abs() < 0.01, "got {y}");
    }

    #[test]
    fn high_shelf_boosts_nyquist() {
        let mut b = Biquad::identity();
        b.high_shelf(48_000.0, 4000.0, -6.0);
        let mut y = 0.0;
        for n in 0..20_000 {
            y = b.process(if n % 2 == 0 { 1.0 } else { -1.0 });
        }
        assert!((y.abs() - db_to_lin(-6.0)).abs() < 0.01, "got {y}");
    }
}
