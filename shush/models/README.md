# Models

## Noise suppression: nothing to download

Shush's noise suppression uses the RNNoise network through the
[`nnnoiseless`](https://crates.io/crates/nnnoiseless) crate. The trained weights are
compiled into the executable, so there is **no model file to download or place here**.

## Accent conversion: bring your own model (experimental)

Accent conversion needs a neural speech model that Shush does not ship. The app talks to
it through a separate "sidecar" process (see
[`docs/accent-conversion.md`](../docs/accent-conversion.md)). If you build or obtain a
model, keep its files in this folder, for example:

```
models/
  README.md
  accent-model/
    config.json
    weights.pt
```

Model weights are ignored by Git (see `.gitignore`) because they are large and often have
their own licenses. Do not commit them.

### Before you use any third-party model

- Take it only from the authors' official page: the link in their paper, their university
  or company page, or a repository they own.
- Read the license. Check that it allows your use, and that it allows redistribution
  before you share it.
- Prefer weights in safe formats (`.safetensors` or `.onnx`). Pickle-based files such as
  `.pt` and `.pth` can run code when loaded, so only load ones from sources you trust.
- Never run pre-built `.exe` files that come with a model repository. Read the code and
  run it in a Python virtual environment.
