//! Accent-conversion stage.
//!
//! The neural model does NOT run inside this exe. It runs in a separate local
//! "sidecar" process (Python/PyTorch, see sidecar/) and Shush talks to it
//! over a loopback TCP socket. That keeps the heavy ML stack out of the audio
//! app and lets you swap models without recompiling.
//!
//! Wire protocol (both directions), little-endian:
//!     u32 n_samples | n_samples x f32     mono, 16 kHz, nominally 1280 per chunk
//! The sidecar may answer with any number of chunks, as late as it needs to.
//!
//! Behaviour:
//!   * switch off            -> frame untouched, no socket, no threads
//!   * on, sidecar offline   -> frame untouched (live passthrough)
//!   * on, sidecar online    -> frame replaced by converted audio (delayed);
//!                              silence while the jitter buffer fills

use crate::dsp::{Biquad, Resampler};
use ringbuf::{traits::*, HeapCons, HeapProd, HeapRb};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SIDECAR_ADDR: &str = "127.0.0.1:7077";
const MODEL_RATE: u32 = 16_000;
const CHUNK: usize = 1_280; // 80 ms at 16 kHz
const PREBUFFER: usize = 4_800; // 100 ms at 48 kHz before playout starts
const MAX_BUF: usize = 24_000; // 500 ms cap so latency can't creep upward

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AccentState {
    Off = 0,
    Offline = 1,
    Buffering = 2,
    Active = 3,
}

// ------------------------------------------------------------ socket thread

struct AccentLink {
    connected: Arc<AtomicBool>,
    to_model: SyncSender<Vec<f32>>,
    from_model: HeapCons<f32>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AccentLink {
    fn start() -> Self {
        let connected = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (to_model, rx) = sync_channel::<Vec<f32>>(64);
        let (prod, from_model) = HeapRb::<f32>::new(MODEL_RATE as usize * 4).split();
        let thread = {
            let (connected, stop) = (connected.clone(), stop.clone());
            thread::Builder::new()
                .name("shush-accent-link".into())
                .spawn(move || link_loop(connected, stop, rx, prod))
                .ok()
        };
        Self { connected, to_model, from_model, stop, thread }
    }
}

impl Drop for AccentLink {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

fn pause(stop: &AtomicBool, ms: u64) {
    for _ in 0..(ms / 50).max(1) {
        if stop.load(Relaxed) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn link_loop(
    connected: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Vec<f32>>,
    mut prod: HeapProd<f32>,
) {
    let addr: SocketAddr = SIDECAR_ADDR.parse().expect("valid sidecar address");
    while !stop.load(Relaxed) {
        let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(300)) {
            Ok(s) => s,
            Err(_) => {
                pause(&stop, 1000);
                continue;
            }
        };
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(5)));
        while rx.try_recv().is_ok() {} // drop anything queued while offline
        connected.store(true, Relaxed);
        run_connection(&mut stream, &stop, &rx, &mut prod);
        connected.store(false, Relaxed);
    }
}

fn run_connection(
    stream: &mut TcpStream,
    stop: &AtomicBool,
    rx: &Receiver<Vec<f32>>,
    prod: &mut HeapProd<f32>,
) {
    let mut acc: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 16_384];
    while !stop.load(Relaxed) {
        // uplink
        while let Ok(chunk) = rx.try_recv() {
            let mut msg = Vec::with_capacity(4 + chunk.len() * 4);
            msg.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            for s in &chunk {
                msg.extend_from_slice(&s.to_le_bytes());
            }
            if stream.write_all(&msg).is_err() {
                return;
            }
        }
        // downlink (5 ms read timeout paces this loop)
        match stream.read(&mut tmp) {
            Ok(0) => return,
            Ok(n) => acc.extend_from_slice(&tmp[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        // reassemble complete frames
        loop {
            if acc.len() < 4 {
                break;
            }
            let n = u32::from_le_bytes([acc[0], acc[1], acc[2], acc[3]]) as usize;
            if n > (1 << 20) {
                return; // garbage on the wire
            }
            let need = 4 + n * 4;
            if acc.len() < need {
                break;
            }
            let samples: Vec<f32> = acc[4..need]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            acc.drain(..need);
            let _ = prod.push_slice(&samples);
        }
    }
}

// -------------------------------------------------------------- DSP stage

pub struct AccentStage {
    link: Option<AccentLink>,
    lp1: Biquad,
    lp2: Biquad,
    up: Resampler,
    chunk16: Vec<f32>,
    rx16: Vec<f32>,
    tmp48: Vec<f32>,
    out48: VecDeque<f32>,
    playing: bool,
    was_online: bool,
}

impl AccentStage {
    pub fn new() -> Self {
        // 4th-order Butterworth low-pass (two biquads) before 48k -> 16k decimation
        let mut lp1 = Biquad::identity();
        let mut lp2 = Biquad::identity();
        lp1.low_pass(48_000.0, 7_000.0, 0.5412);
        lp2.low_pass(48_000.0, 7_000.0, 1.3066);
        Self {
            link: None,
            lp1,
            lp2,
            up: Resampler::new(MODEL_RATE, 48_000),
            chunk16: Vec::with_capacity(CHUNK + 256),
            rx16: vec![0.0; 4096],
            tmp48: Vec::with_capacity(16_384),
            out48: VecDeque::with_capacity(MAX_BUF + 4096),
            playing: false,
            was_online: false,
        }
    }

    fn reset(&mut self) {
        self.chunk16.clear();
        self.out48.clear();
        self.playing = false;
        self.was_online = false;
    }

    /// Processes one 10 ms, 48 kHz frame (length must be a multiple of 3).
    pub fn process(&mut self, frame: &mut [f32], enabled: bool) -> AccentState {
        if !enabled {
            if self.link.is_some() {
                self.link = None; // Drop stops the socket thread
                self.reset();
            }
            return AccentState::Off;
        }
        if self.link.is_none() {
            self.link = Some(AccentLink::start());
        }
        let link = self.link.as_mut().unwrap();

        if !link.connected.load(Relaxed) {
            while link.from_model.try_pop().is_some() {}
            if self.was_online {
                self.reset();
            }
            return AccentState::Offline; // frame untouched = live passthrough
        }
        self.was_online = true;

        // uplink: low-pass, keep every 3rd sample -> 16 kHz, ship 80 ms chunks
        for (i, &s) in frame.iter().enumerate() {
            let y = self.lp2.process(self.lp1.process(s));
            if i % 3 == 0 {
                self.chunk16.push(y);
            }
        }
        if self.chunk16.len() >= CHUNK {
            let chunk = std::mem::replace(&mut self.chunk16, Vec::with_capacity(CHUNK + 256));
            let _ = link.to_model.try_send(chunk); // never block the audio thread
        }

        // downlink: whatever the model has produced so far, 16 kHz -> 48 kHz
        let n = link.from_model.pop_slice(&mut self.rx16);
        if n > 0 {
            self.tmp48.clear();
            self.up.process(&self.rx16[..n], &mut self.tmp48);
            self.out48.extend(self.tmp48.iter().copied());
        }
        if self.out48.len() > MAX_BUF {
            let excess = self.out48.len() - MAX_BUF;
            self.out48.drain(..excess);
        }

        // playout with a small jitter buffer
        if !self.playing && self.out48.len() >= PREBUFFER {
            self.playing = true;
        }
        if self.playing && self.out48.len() >= frame.len() {
            for s in frame.iter_mut() {
                *s = self.out48.pop_front().unwrap_or(0.0);
            }
            AccentState::Active
        } else {
            self.playing = false; // underrun: re-buffer
            frame.fill(0.0);
            AccentState::Buffering
        }
    }
}
