<p align="center">
  <img src="assets/images/banner.png" alt="Shush: hush the noise, keep your voice" width="720">
</p>

# Shush

Real-time microphone noise cancellation for Windows, in the spirit of Krisp. Shush cleans
your voice before it reaches **Zoom, Google Meet, Discord, Teams or OBS**: keyboard clicks,
fans and background hum disappear, your voice stays.

One small native app, written in Rust. It runs fully offline: nothing is uploaded and no
audio is stored.

<!-- Add a screenshot of the app here, saved as assets/images/screenshot.png:
![Shush window](assets/images/screenshot.png)
-->

## Features

- **AI noise suppression** with RNNoise, running locally in real time
- **Hard reduce**: silence everything that isn't speech, with adjustable sensitivity
- **Works in any app** through a virtual audio cable (VB-Cable)
- **Voice tuning**: input/output gain and a three-band EQ
- **Live level meter**: what your mic hears versus what others hear
- **Headphone monitoring** ("Hear myself")
- **System tray**: runs in the background, quick controls from the tray menu
- **Remembers your settings** and can start hidden with Windows
- **Minimalist dark interface** with setup warnings that catch common mistakes
- **Accent conversion (experimental)**: plumbing for an external model, see
  [docs/accent-conversion.md](docs/accent-conversion.md)

## How it works

```
Mic ─► resample 48 kHz ─► RNNoise ─► (hard gate) ─► (accent) ─► EQ ─► gain ─┬─► CABLE Input ─► apps use "CABLE Output"
                                                                            └─► your headphones (optional)
```

Windows can't create a virtual microphone without a signed driver, so Shush plays the
cleaned audio into a virtual audio cable and your apps record from the other end of it.
Details: [docs/architecture.md](docs/architecture.md).

## Quick start

1. Install [VB-Cable](https://vb-audio.com/Cable/) and restart Windows.
2. Install [Rust](https://rustup.rs) and the Visual Studio Build Tools
   (*Desktop development with C++*).
3. Build and run:
   ```
   git clone https://github.com/BlysOng/Noise-Cancellation-SHUSH-/.git
   cd YOUR_REPO
   cargo run --release
   ```
4. In Shush, choose your **real microphone** and send to **CABLE Input**, then press the power button.
5. In your meeting app, choose **CABLE Output** as the microphone.

Full instructions: [docs/installation.md](docs/installation.md) ·
How to use it: [docs/usage.md](docs/usage.md)

## Project structure

```
shush/
├── src/
│   ├── main.rs              application window and layout
│   ├── lib.rs               library root (used by the tests)
│   ├── audio_processing.rs  devices, audio streams, processing loop
│   ├── noise_reduction.rs   RNNoise wrapper and hard-reduce gate
│   ├── dsp.rs               resampler, filters, EQ
│   ├── accent.rs            accent-conversion stage (sidecar link)
│   ├── settings.rs          saved settings
│   ├── shared.rs            settings and meters shared between threads
│   ├── tray.rs              system tray icon and menu
│   └── ui/                  theme and custom widgets
├── sidecar/                 reference accent-conversion server
├── assets/
│   ├── icons/               logo and app icons
│   ├── images/              README banner
│   └── make_logo.py         regenerates icons and banner
├── models/README.md         about models (nothing to download for noise cancellation)
├── tests/                   Rust and Python tests
├── docs/                    installation, usage, architecture, accent conversion
├── .github/workflows/       CI: build and test on Windows
├── build.rs                 embeds the icon in the .exe
├── Cargo.toml               Rust dependencies
├── requirements.txt         optional Python tooling
├── CHANGELOG.md
├── LICENSE
└── README.md
```

## Development

```
cargo test                                      # Rust tests
python -m unittest discover -s tests -v         # sidecar protocol tests
python assets/make_logo.py                      # rebuild icons and banner (needs Pillow)
```

After your first successful build, commit the generated `Cargo.lock` so builds are reproducible.

## Limitations

- Windows 10/11 only.
- RNNoise handles steady noise (fans, keyboards, hum) well. It is weaker against other
  people talking in the background.
- Accent conversion needs a model you supply, and real models add noticeable delay.
- Linear resampling is used for speed. It suits speech but is not audiophile quality.

## Roadmap

- Denoise the incoming call audio too (loopback capture)
- Better resampler and a latency readout
- Stronger noise model (for example DeepFilterNet through ONNX Runtime)
- Windows installer

## Contributing

Issues and pull requests are welcome. Please run `cargo test` first and describe what you
changed in `CHANGELOG.md`.

## License and credits

Shush is released under the [MIT License](LICENSE).

- [RNNoise](https://gitlab.xiph.org/xiph/rnnoise) (Xiph.Org / Mozilla) and its Rust port
  [`nnnoiseless`](https://crates.io/crates/nnnoiseless) do the noise suppression and are BSD-licensed.
- Built with [`cpal`](https://crates.io/crates/cpal), [`egui`/`eframe`](https://github.com/emilk/egui),
  [`ringbuf`](https://crates.io/crates/ringbuf) and [`tray-icon`](https://crates.io/crates/tray-icon),
  each under its own license (run `cargo tree` to list them).
- [VB-Cable](https://vb-audio.com/Cable/) is a separate product by VB-Audio Software. Install it
  yourself and check its license before bundling it with anything you distribute.

Inspired by Krisp and by open-source noise-cancellation projects such as PureMic Noise Reducer.
Shush's code is written independently.
