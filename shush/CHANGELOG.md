# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project uses [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-11-29

First public release.

### Added
- Real-time microphone noise suppression using RNNoise (through the `nnnoiseless` crate).
- "Hard reduce" gate that silences everything RNNoise does not consider speech, with an adjustable sensitivity.
- Audio routing to a virtual audio cable (VB-Cable) so Zoom, Google Meet, Discord, Teams and OBS can use the cleaned voice as a microphone.
- Optional headphone monitoring ("Hear myself") with its own volume.
- Input gain, output gain and a three-band voice EQ (bass, mid, treble).
- Live level meter showing what the mic hears versus what leaves Shush.
- Minimalist dark interface with a one-tap power button and collapsible sections.
- Setup warnings, for example when the microphone is set to the virtual cable.
- System tray icon with quick controls (noise suppression, hard reduce, accent conversion, quit); closing the window keeps Shush running.
- Saved settings in `%APPDATA%\Shush\settings.txt`, restored on launch; `--tray` flag to start hidden.
- Experimental accent-conversion stage that talks to an external model "sidecar" over a local socket, with a pass-through reference sidecar and a documented protocol.
- Shush logo, icons and embedded `.exe` icon.
- Unit and integration tests (Rust and Python) and a GitHub Actions workflow for Windows.
