# Accent conversion (experimental)

Shush has the plumbing for accent conversion, but **no model is bundled**. With the
included sidecar the feature is a pass-through, so you can test the pipeline without any
machine learning. A real model has to be supplied.

## How it works

```
Shush ──(16 kHz mono, 80 ms chunks)──►  sidecar (127.0.0.1:7077)  ──►  model
Shush ◄──(converted audio, any size)──  sidecar
```

- Shush low-pass filters at 7 kHz, drops from 48 kHz to 16 kHz, and sends chunks of
  1,280 samples (80 ms).
- Converted audio comes back at 16 kHz, is brought back up to 48 kHz and continues through
  EQ and gain.
- A 100 ms jitter buffer smooths playback. While it fills, Shush outputs silence.
- If the sidecar is not running, your voice passes through unchanged and the status says so.
- The sidecar only listens on the loopback address. Never expose it to the network.

## Wire protocol

Both directions, little-endian:

```
u32 n_samples | n_samples x float32
```

Mono, 16 kHz, nominally 1,280 samples per chunk. The sidecar may reply with any number of
chunks, as late as the model needs. See `tests/test_sidecar_protocol.py`.

## Try the plumbing

```
python sidecar/sidecar_server.py                 # pass-through, no delay
python sidecar/sidecar_server.py --delay-ms 800  # pretend to be a slow model
```

Then switch on **Accent conversion** in Shush (or from the tray menu).

## Plugging in a real model

Edit `Converter.load()` and `Converter.convert()` in `sidecar/sidecar_server.py`. A streaming
model keeps its own state between calls and returns the audio it can produce so far.

## What to expect

- **Delay**: published streaming research models need look-ahead, so expect roughly a second
  of delay. That is noticeable in a live call.
- **Hardware**: such models were evaluated on a GPU. Running them in real time on a CPU
  may not be possible.
- **Training**: models are trained on accented-speech datasets and target a specific native
  accent. Training one yourself needs substantial data and GPU time.

## Research reference

*Streaming Non-Autoregressive Model for Accent Conversion and Pronunciation Improvement*
(Interspeech 2025, arXiv:2506.16580). Read the paper and use only the code and weights its
authors link from it. Check the license before using or sharing anything.

## Staying safe with third-party models

See [`models/README.md`](../models/README.md): official sources only, read the license,
prefer `.safetensors` or `.onnx`, never run bundled executables.
