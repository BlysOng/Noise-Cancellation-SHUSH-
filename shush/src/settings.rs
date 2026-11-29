//! Tiny key=value settings file in %APPDATA%\Shush\settings.txt

use std::fs;
use std::path::PathBuf;

fn dir() -> Option<PathBuf> {
    let mut p = PathBuf::from(std::env::var_os("APPDATA")?);
    p.push("Shush");
    Some(p)
}

pub fn read() -> Option<String> {
    let d = dir()?;
    if let Ok(s) = fs::read_to_string(d.join("settings.txt")) {
        return Some(s);
    }
    // first run after the rename: pick up settings from the old folder
    let mut old = d.clone();
    old.pop();
    old.push("QuietMic");
    fs::read_to_string(old.join("settings.txt")).ok()
}

pub fn write(text: &str) {
    if let Some(d) = dir() {
        let _ = fs::create_dir_all(&d);
        let _ = fs::write(d.join("settings.txt"), text);
    }
}
