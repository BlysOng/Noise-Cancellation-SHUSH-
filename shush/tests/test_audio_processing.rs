//! Integration tests for Shush's audio building blocks (no audio hardware needed).
//! Run with: cargo test

use shush::dsp::{db_to_lin, rms, Biquad, Equalizer, Resampler};
use shush::noise_reduction::{Gate, NoiseReducer, FRAME_SIZE};
use std::f32::consts::PI;

fn sine(freq: f32, rate: f32, n: usize, amp: f32) -> Vec<f32> {
    (0..n).map(|i| amp * (2.0 * PI * freq * i as f32 / rate).sin()).collect()
}

/// Deterministic white noise in -amp..amp (simple LCG, so tests never flake).
fn white_noise(n: usize, seed: &mut u32, amp: f32) -> Vec<f32> {
    (0..n)
        .map(|_| {
            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((*seed >> 8) as f32 / 8_388_608.0 - 1.0) * amp
        })
        .collect()
}

// ------------------------------------------------------------- resampler

#[test]
fn resampler_same_rate_is_identity() {
    let mut r = Resampler::new(48_000, 48_000);
    let input = sine(440.0, 48_000.0, 960, 0.5);
    let mut out = Vec::new();
    r.process(&input, &mut out);
    assert_eq!(out, input);
}

#[test]
fn resampler_44k_to_48k_keeps_duration() {
    let mut r = Resampler::new(44_100, 48_000);
    let input = vec![0.25f32; 44_100];
    let mut out = Vec::new();
    r.process(&input, &mut out);
    assert!((out.len() as i64 - 48_000).abs() < 4, "got {} samples", out.len());
}

#[test]
fn resampler_keeps_tone_level_across_chunks() {
    let mut r = Resampler::new(44_100, 48_000);
    let input = sine(440.0, 44_100.0, 44_100, 0.5);
    let mut out = Vec::new();
    for chunk in input.chunks(441) {
        r.process(chunk, &mut out); // like real audio callbacks: many small chunks
    }
    let level = rms(&out[200..]);
    let expected = 0.5 / 2f32.sqrt();
    assert!((level - expected).abs() < 0.03 * expected, "rms {level} vs {expected}");
}

// -------------------------------------------------------------------- EQ

#[test]
fn flat_equalizer_is_transparent() {
    let mut eq = Equalizer::new(48_000.0);
    eq.set_gains(0.0, 0.0, 0.0);
    let mut signal = sine(1_000.0, 48_000.0, 4_800, 0.4);
    let before = rms(&signal);
    eq.process(&mut signal);
    assert!((rms(&signal) - before).abs() < 0.005 * before);
}

#[test]
fn bass_boost_raises_low_frequencies() {
    let mut eq = Equalizer::new(48_000.0);
    eq.set_gains(6.0, 0.0, 0.0);
    let mut signal = sine(100.0, 48_000.0, 48_000, 0.2);
    let before = rms(&signal[24_000..]);
    eq.process(&mut signal);
    let ratio = rms(&signal[24_000..]) / before;
    assert!(ratio > 1.4 && ratio < db_to_lin(6.0) + 0.05, "ratio {ratio}");
}

#[test]
fn low_pass_blocks_high_frequencies_and_keeps_voice() {
    let make = || {
        let mut b = Biquad::identity();
        b.low_pass(48_000.0, 7_000.0, 0.7071);
        b
    };
    let run = |freq: f32| {
        let mut b = make();
        let input = sine(freq, 48_000.0, 48_000, 0.5);
        let out: Vec<f32> = input.iter().map(|&x| b.process(x)).collect();
        rms(&out[24_000..]) / rms(&input[24_000..])
    };
    assert!(run(500.0) > 0.95, "voice band should pass");
    assert!(run(20_000.0) < 0.25, "near-Nyquist should be strongly cut");
}

// ------------------------------------------------------------- noise gate

#[test]
fn gate_closes_on_silence_and_reopens_on_speech() {
    let mut gate = Gate::new();
    let mut frame = vec![0.5f32; FRAME_SIZE];

    for _ in 0..20 {
        frame.fill(0.5);
        gate.process(&mut frame, 0.0, 0.5); // no speech
    }
    assert!(frame.iter().all(|s| s.abs() < 1e-3), "gate should be fully closed");

    for _ in 0..2 {
        frame.fill(0.5);
        gate.process(&mut frame, 1.0, 0.5); // speech again
    }
    assert!(frame[FRAME_SIZE - 1] > 0.49, "gate should be fully open again");
}

// --------------------------------------------------------- noise reduction

#[test]
fn frame_size_matches_rnnoise() {
    assert_eq!(FRAME_SIZE, 480); // 10 ms at 48 kHz
}

#[test]
fn reducer_is_a_passthrough_when_suppression_is_off() {
    let mut reducer = NoiseReducer::new();
    let original = sine(300.0, 48_000.0, FRAME_SIZE, 0.3);
    let mut frame = original.clone();
    let vad = reducer.process(&mut frame, false, false, 0.5);
    assert_eq!(frame, original);
    assert_eq!(vad, 1.0);
}

#[test]
fn reducer_attenuates_white_noise() {
    let mut reducer = NoiseReducer::new();
    let mut seed = 12345u32;
    let (mut e_in, mut e_out) = (0.0f32, 0.0f32);
    for i in 0..100 {
        let mut frame = white_noise(FRAME_SIZE, &mut seed, 0.1);
        let input_rms = rms(&frame);
        reducer.process(&mut frame, true, false, 0.5);
        if i >= 80 {
            // measure after RNNoise has settled
            e_in += input_rms;
            e_out += rms(&frame);
        }
    }
    assert!(e_out < 0.8 * e_in, "noise barely reduced: in {e_in}, out {e_out}");
}

#[test]
fn hard_reduce_is_never_louder_than_soft_reduce() {
    let (mut soft, mut hard) = (NoiseReducer::new(), NoiseReducer::new());
    let mut seed = 777u32;
    let (mut e_soft, mut e_hard) = (0.0f32, 0.0f32);
    for i in 0..100 {
        let input = white_noise(FRAME_SIZE, &mut seed, 0.1);
        let (mut a, mut b) = (input.clone(), input);
        soft.process(&mut a, true, false, 0.5);
        hard.process(&mut b, true, true, 0.5);
        if i >= 50 {
            e_soft += a.iter().map(|s| s * s).sum::<f32>();
            e_hard += b.iter().map(|s| s * s).sum::<f32>();
        }
    }
    assert!(e_hard <= e_soft * 1.0001, "hard {e_hard} vs soft {e_soft}");
}
