# Installation

Shush runs on **Windows 10 and 11 (64-bit)**.

## What you need

| Requirement | Why | Where to get it |
| --- | --- | --- |
| Rust (via `rustup`) | Compiles Shush | https://rustup.rs |
| Visual Studio Build Tools, workload **Desktop development with C++** | Rust on Windows needs Microsoft's linker | https://visualstudio.microsoft.com/downloads/ (under "Tools for Visual Studio") |
| VB-Cable virtual audio device | Lets Zoom, Meet and other apps hear the cleaned audio as a microphone | https://vb-audio.com/Cable/ |
| Python 3.10+ *(optional)* | Only for the accent-conversion sidecar, the Python tests and regenerating the logo | https://www.python.org |

VS Code is optional. If you use it, add the **rust-analyzer** extension. The extension
only adds editor features: it does not replace `rustup` or the Build Tools.

## Steps

1. **Install the Build Tools.** Run the installer, tick *Desktop development with C++*,
   and finish. It is several GB.
2. **Install Rust.** Download and run `rustup-init.exe`, then press Enter for the
   default install. Close and reopen your terminal (or VS Code) afterwards.
3. **Check the tools.**
   ```
   rustc --version
   cargo --version
   ```
4. **Install VB-Cable.** Extract the download, right-click the setup file, choose
   *Run as administrator*, then **restart Windows**.
5. **Get the code and build it.**
   ```
   git clone https://github.com/YOUR_USERNAME/YOUR_REPO.git
   cd YOUR_REPO
   cargo build --release
   ```
   The first build downloads the dependencies and can take several minutes.
6. **Run it.** Double-click `target\release\shush.exe`, or run `cargo run --release`.

You only build once. After that, launch `shush.exe` like any other program. Rebuild only
when the source code changes.

## Run the tests

```
cargo test
python -m unittest discover -s tests -v
```

## Optional: start with Windows, hidden in the tray

1. Press `Win + R`, type `shell:startup`, press Enter.
2. Create a shortcut there whose target is `"C:\path\to\shush.exe" --tray`.

## Troubleshooting

| Problem | Fix |
| --- | --- |
| `linker 'link.exe' not found` | The C++ Build Tools are missing. Install them (step 1) and reopen the terminal. |
| `cargo` is not recognised | Close and reopen the terminal after installing Rust. |
| "CABLE Input" is not in Shush's device list | Restart Windows after installing VB-Cable, then press *Refresh devices*. |
| Build warning "could not embed the exe icon" | Harmless. The build still succeeds and the exe just has the default icon. |
| Meters stay flat | Check Settings > Privacy & security > Microphone and allow desktop apps. Also make sure Microphone is your real mic, not the cable. |

## Updating

Pull the latest code, run `cargo build --release` again, and replace your old `shush.exe`.
