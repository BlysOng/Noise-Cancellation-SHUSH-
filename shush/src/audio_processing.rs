//! Audio engine: mic -> (48 kHz mono) -> RNNoise -> gate -> EQ -> sinks.
//!
//! Threads:
//!   * cpal input callback   -> pushes raw mono samples into a ring buffer
//!   * DSP worker (this file) -> pulls, processes 10 ms frames, pushes to sinks
//!   * cpal output callbacks -> pop from their own ring buffers
//! The ring buffers are lock-free, so no callback ever waits on a mutex.

use crate::accent::AccentStage;
use crate::dsp::{db_to_lin, rms, Equalizer, Resampler};
use crate::noise_reduction::{NoiseReducer, FRAME_SIZE};
use crate::shared::Shared;
use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, Host, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use ringbuf::{traits::*, HeapCons, HeapProd, HeapRb};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const RNNOISE_RATE: u32 = 48_000;
const FRAME: usize = FRAME_SIZE; // 480 samples = 10 ms

// ------------------------------------------------------------ device lookup

pub fn input_names() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|it| it.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

pub fn output_names() -> Vec<String> {
    cpal::default_host()
        .output_devices()
        .map(|it| it.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

pub fn default_input_name() -> Option<String> {
    cpal::default_host().default_input_device()?.name().ok()
}

pub fn default_output_name() -> Option<String> {
    cpal::default_host().default_output_device()?.name().ok()
}

fn find_input(host: &Host, name: &str) -> Option<Device> {
    host.input_devices().ok()?.find(|d| d.name().map_or(false, |n| n == name))
}

fn find_output(host: &Host, name: &str) -> Option<Device> {
    host.output_devices().ok()?.find(|d| d.name().map_or(false, |n| n == name))
}

// ------------------------------------------------------------------ streams

fn input_stream<T>(dev: &Device, sc: &StreamConfig, mut prod: HeapProd<f32>) -> Result<Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = sc.channels as usize;
    let mut mono: Vec<f32> = Vec::with_capacity(8192);
    let stream = dev.build_input_stream(
        sc,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            mono.clear();
            for frame in data.chunks(ch) {
                let mut acc = 0.0f32;
                for s in frame {
                    acc += f32::from_sample(*s);
                }
                mono.push(acc / ch as f32);
            }
            let _ = prod.push_slice(&mono); // drop on overflow rather than block
        },
        |e| eprintln!("input stream error: {e}"),
        None,
    )?;
    Ok(stream)
}

fn output_stream<T>(dev: &Device, sc: &StreamConfig, mut cons: HeapCons<f32>) -> Result<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let ch = sc.channels as usize;
    let stream = dev.build_output_stream(
        sc,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(ch) {
                let v = T::from_sample(cons.try_pop().unwrap_or(0.0));
                for out in frame.iter_mut() {
                    *out = v;
                }
            }
        },
        |e| eprintln!("output stream error: {e}"),
        None,
    )?;
    Ok(stream)
}

/// One destination for processed audio (virtual mic cable or headphones).
struct Sink {
    prod: HeapProd<f32>,
    rs: Resampler,
    buf: Vec<f32>,
    is_monitor: bool,
}

fn open_sink(host: &Host, name: &str, is_monitor: bool) -> Result<(Stream, Sink)> {
    let dev = find_output(host, name).ok_or_else(|| anyhow!("Output device not found: {name}"))?;
    let cfg = dev
        .default_output_config()
        .with_context(|| format!("Cannot read format of '{name}'"))?;
    let rate = cfg.sample_rate().0;
    let sc: StreamConfig = cfg.config();
    let (prod, cons) = HeapRb::<f32>::new(rate as usize / 2).split();

    let stream = match cfg.sample_format() {
        SampleFormat::F32 => output_stream::<f32>(&dev, &sc, cons)?,
        SampleFormat::I16 => output_stream::<i16>(&dev, &sc, cons)?,
        SampleFormat::U16 => output_stream::<u16>(&dev, &sc, cons)?,
        SampleFormat::I32 => output_stream::<i32>(&dev, &sc, cons)?,
        other => return Err(anyhow!("Unsupported output sample format: {other:?}")),
    };
    let sink = Sink {
        prod,
        rs: Resampler::new(RNNOISE_RATE, rate),
        buf: Vec::with_capacity(2048),
        is_monitor,
    };
    Ok((stream, sink))
}

// ------------------------------------------------------------------- engine

pub struct EngineConfig {
    pub mic: String,
    pub virtual_out: Option<String>,
    pub monitor_out: Option<String>,
}

pub struct Engine {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    _streams: Vec<Stream>, // kept alive; dropped after the worker is joined
}

impl Engine {
    pub fn start(cfg: &EngineConfig, shared: Arc<Shared>) -> Result<Engine> {
        if cfg.virtual_out.is_none() && cfg.monitor_out.is_none() {
            return Err(anyhow!("Pick a virtual-cable output and/or a monitor output."));
        }
        let host = cpal::default_host();

        // outputs first, so they are ready when audio starts flowing
        let mut streams: Vec<Stream> = Vec::new();
        let mut sinks: Vec<Sink> = Vec::new();
        for (name, is_monitor) in [(&cfg.virtual_out, false), (&cfg.monitor_out, true)] {
            if let Some(n) = name {
                let (st, sink) = open_sink(&host, n, is_monitor)?;
                streams.push(st);
                sinks.push(sink);
            }
        }

        // microphone
        let mic = find_input(&host, &cfg.mic)
            .ok_or_else(|| anyhow!("Microphone not found: {}", cfg.mic))?;
        let in_cfg = mic
            .default_input_config()
            .with_context(|| format!("Cannot read format of '{}'", cfg.mic))?;
        let in_rate = in_cfg.sample_rate().0;
        let sc: StreamConfig = in_cfg.config();
        let (prod, cons) = HeapRb::<f32>::new(in_rate as usize / 2).split();
        let in_stream = match in_cfg.sample_format() {
            SampleFormat::F32 => input_stream::<f32>(&mic, &sc, prod)?,
            SampleFormat::I16 => input_stream::<i16>(&mic, &sc, prod)?,
            SampleFormat::U16 => input_stream::<u16>(&mic, &sc, prod)?,
            SampleFormat::I32 => input_stream::<i32>(&mic, &sc, prod)?,
            other => return Err(anyhow!("Unsupported input sample format: {other:?}")),
        };

        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let stop = stop.clone();
            thread::Builder::new()
                .name("shush-dsp".into())
                .spawn(move || dsp_loop(stop, shared, cons, in_rate, sinks))?
        };

        for s in &streams {
            s.play()?;
        }
        in_stream.play()?;
        streams.push(in_stream);

        Ok(Engine { stop, worker: Some(worker), _streams: streams })
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

// --------------------------------------------------------------- DSP worker

fn dsp_loop(
    stop: Arc<AtomicBool>,
    shared: Arc<Shared>,
    mut cons: HeapCons<f32>,
    in_rate: u32,
    mut sinks: Vec<Sink>,
) {
    let mut reducer = NoiseReducer::new();
    let mut rs_in = Resampler::new(in_rate, RNNOISE_RATE);
    let mut eq = Equalizer::new(RNNOISE_RATE as f32);
    let mut accent = AccentStage::new();

    let mut raw = vec![0.0f32; 2048];
    let mut at48: Vec<f32> = Vec::with_capacity(4096);
    let mut pending: Vec<f32> = Vec::with_capacity(4096);
    let mut frame = [0.0f32; FRAME];
    let mut monitor_frame = [0.0f32; FRAME];

    while !stop.load(Relaxed) {
        let n = cons.pop_slice(&mut raw);
        if n == 0 {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        at48.clear();
        rs_in.process(&raw[..n], &mut at48);
        pending.extend_from_slice(&at48);

        while pending.len() >= FRAME {
            // --- input gain (clipped so RNNoise never sees out-of-range audio)
            let in_gain = db_to_lin(shared.in_gain_db.get());
            for (dst, src) in frame.iter_mut().zip(&pending[..FRAME]) {
                *dst = (src * in_gain).clamp(-1.0, 1.0);
            }
            pending.drain(..FRAME);
            shared.in_level.set(rms(&frame));

            // --- noise suppression (+ optional hard gate)
            let vad = reducer.process(
                &mut frame,
                shared.suppress.load(Relaxed),
                shared.hard_mode.load(Relaxed),
                shared.vad_threshold.get(),
            );
            shared.voice_prob.set(vad);

            // --- optional accent conversion through the local model sidecar
            let st = accent.process(&mut frame, shared.accent_on.load(Relaxed));
            shared.accent_state.store(st as u8, Relaxed);

            // --- EQ, output gain, safety clip
            eq.set_gains(
                shared.eq_bass_db.get(),
                shared.eq_mid_db.get(),
                shared.eq_treble_db.get(),
            );
            eq.process(&mut frame);
            let out_gain = db_to_lin(shared.out_gain_db.get());
            for s in frame.iter_mut() {
                *s = (*s * out_gain).clamp(-1.0, 1.0);
            }
            shared.out_level.set(rms(&frame));

            // --- fan out to the sinks
            let mon_on = shared.monitor_on.load(Relaxed);
            let mon_vol = shared.monitor_vol.get();
            for (d, s) in monitor_frame.iter_mut().zip(frame.iter()) {
                *d = s * mon_vol;
            }
            for sink in sinks.iter_mut() {
                if sink.is_monitor && !mon_on {
                    continue;
                }
                sink.buf.clear();
                let src: &[f32] = if sink.is_monitor { &monitor_frame } else { &frame };
                sink.rs.process(src, &mut sink.buf);
                let _ = sink.prod.push_slice(&sink.buf);
            }
        }
    }
}
