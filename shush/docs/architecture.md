# Architecture

## Signal path

```
Microphone (WASAPI via cpal)
   |  mono, device sample rate
   v
ring buffer ──► resample to 48 kHz ──► input gain (clipped)
                                          |
                                          v
                     RNNoise denoise (480-sample / 10 ms frames)
                                          |
                          optional hard gate (speech probability)
                                          |
                    optional accent conversion (local sidecar)
                                          |
                          3-band EQ ──► output gain ──► safety clip
                                          |
                    ┌─────────────────────┴───────────────────┐
                    v                                         v
        resample ──► ring buffer ──► CABLE Input      resample ──► ring buffer ──► headphones
        (apps read "CABLE Output")                    (only when "Hear myself" is on)
```

Windows cannot create a virtual microphone without a signed kernel driver, so Shush
plays the cleaned audio into a virtual audio cable and apps record from its other end.

## Threads

| Thread | Job |
| --- | --- |
| UI (main) | egui window, tray icon, owns the audio streams (they are not `Send`) |
| cpal input callback | Downmixes to mono and pushes samples into a lock-free ring buffer |
| `shush-dsp` worker | Pulls samples, runs the whole processing chain, feeds the output buffers |
| cpal output callbacks | Pop from their own ring buffers; play silence on underrun |
| `shush-accent-link` | Only while accent conversion is on: socket I/O with the sidecar |

Nothing in an audio callback waits on a lock. The UI and worker share settings and meters
through relaxed atomics (`src/shared.rs`).

## Modules

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Application window, layout, device selection, start/stop, settings glue |
| `src/audio_processing.rs` | Device discovery, cpal streams, ring buffers and the DSP worker loop |
| `src/noise_reduction.rs` | RNNoise wrapper and the hard-reduce gate |
| `src/dsp.rs` | Resampler, biquad filters, three-band EQ (dependency-free) |
| `src/accent.rs` | Accent-conversion stage and the socket link to the sidecar |
| `src/shared.rs` | Atomic settings and meters shared between threads |
| `src/settings.rs` | Reads and writes `%APPDATA%\Shush\settings.txt` |
| `src/tray.rs` | Tray icon, quick-controls menu, show/hide of the window |
| `src/ui/` | `theme.rs` (colours, styling) and `widgets.rs` (switch, power button, meter, card) |
| `sidecar/` | Reference accent-conversion server (pass-through) |
| `assets/` | Logo, icons (also compiled into the app) and README banner |

## Design decisions

- **RNNoise through `nnnoiseless`**: pure Rust, no C toolchain or model files, small CPU cost.
- **egui**: one native executable, no web view or Node toolchain.
- **Window shown/hidden with Win32 calls**: a hidden window gets no redraw events, so
  egui could never act on a "show" command sent to it.
- **Accent conversion in a sidecar**: the machine-learning stack stays out of the audio app,
  and models can be swapped without recompiling.
- **Linear resampling**: good enough for speech. Replace it with a sinc resampler if you
  need higher fidelity.
