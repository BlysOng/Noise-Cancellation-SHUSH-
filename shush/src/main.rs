#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, vec2, Align, Layout, RichText};
use shush::audio_processing::{self, Engine, EngineConfig};
use shush::shared::{AtomicF32, Shared};
use shush::{settings, tray, ui};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

fn main() -> eframe::Result<()> {
    // `shush.exe --tray` starts hidden in the system tray (for the Startup folder)
    let start_hidden = std::env::args().any(|a| a == "--tray");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tray::WINDOW_TITLE)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: include_bytes!("../assets/icons/window64.rgba").to_vec(),
                width: 64,
                height: 64,
            }))
            .with_visible(!start_hidden)
            .with_inner_size([380.0, 620.0])
            .with_min_inner_size([340.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Shush",
        options,
        Box::new(|cc| {
            ui::apply_theme(&cc.egui_ctx);
            Ok(Box::new(App::new(cc.egui_ctx.clone())))
        }),
    )
}

#[derive(Default)]
struct Actions {
    toggle: bool,
    refresh: bool,
    dev_changed: bool,
    hide: bool,
    quit: bool,
}

struct App {
    shared: Arc<Shared>,
    engine: Option<Engine>,
    logo: egui::TextureHandle,
    mics: Vec<String>,
    outs: Vec<String>,
    mic: String,
    virt: String,
    monitor: String,
    cable_found: bool,
    error: Option<String>,
    in_meter: f32,
    out_meter: f32,
    quitting: bool,
    last_saved: String,
}

fn is_cable_input(name: &str) -> bool {
    name.to_lowercase().contains("cable input")
}

fn is_cable_output(name: &str) -> bool {
    name.to_lowercase().contains("cable output")
}

fn level_norm(rms: f32) -> f32 {
    ((20.0 * (rms + 1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0)
}

impl App {
    fn new(ctx: egui::Context) -> Self {
        let logo = ctx.load_texture(
            "shush-logo",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], include_bytes!("../assets/icons/window64.rgba")),
            egui::TextureOptions::LINEAR,
        );
        let mut app = App {
            shared: Arc::new(Shared::default()),
            engine: None,
            logo,
            mics: vec![],
            outs: vec![],
            mic: audio_processing::default_input_name().unwrap_or_default(),
            virt: String::new(),
            monitor: audio_processing::default_output_name().unwrap_or_default(),
            cable_found: false,
            error: None,
            in_meter: 0.0,
            out_meter: 0.0,
            quitting: false,
            last_saved: String::new(),
        };
        app.refresh_devices();
        if let Some(c) = app.outs.iter().find(|n| is_cable_input(n)) {
            app.virt = c.clone();
        }
        let was_running = app.apply_settings();
        app.fix_mic();
        tray::install(ctx, app.shared.clone());
        if was_running {
            app.start(); // resume cleaning right away, even if the window is hidden
        }
        app.last_saved = app.settings_string();
        app
    }

    fn refresh_devices(&mut self) {
        self.mics = audio_processing::input_names();
        self.outs = audio_processing::output_names();
        self.cable_found = self.outs.iter().any(|n| is_cable_input(n));
    }

    /// The virtual cable is never a sensible microphone for Shush to listen to.
    fn fix_mic(&mut self) {
        if self.mic.is_empty() || is_cable_output(&self.mic) {
            if let Some(m) = self.mics.iter().find(|n| !is_cable_output(n)) {
                self.mic = m.clone();
            }
        }
    }

    fn setup_issue(&self) -> Option<&'static str> {
        if !self.cable_found {
            Some("Virtual cable not found. Install VB-Cable, restart, then press Refresh.")
        } else if is_cable_output(&self.mic) {
            Some("That microphone is the virtual cable. Pick your real microphone under Devices.")
        } else if !self.virt.is_empty() && !is_cable_input(&self.virt) {
            Some("Zoom and Meet only hear Shush when \"Send to\" is CABLE Input.")
        } else {
            None
        }
    }

    fn start(&mut self) {
        self.error = None;
        if self.mic.is_empty() {
            self.error = Some("Choose a microphone first.".into());
            return;
        }
        if is_cable_output(&self.mic) {
            self.error = Some("Pick your real microphone, not the virtual cable.".into());
            return;
        }
        let opt = |s: &String| if s.is_empty() { None } else { Some(s.clone()) };
        let cfg = EngineConfig {
            mic: self.mic.clone(),
            virtual_out: opt(&self.virt),
            monitor_out: opt(&self.monitor),
        };
        match Engine::start(&cfg, self.shared.clone()) {
            Ok(e) => self.engine = Some(e),
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    fn stop(&mut self) {
        self.engine = None; // Drop joins the worker and closes the streams
    }

    fn settings_string(&self) -> String {
        let sh = &self.shared;
        let b = |v: bool| if v { "1" } else { "0" };
        format!(
            "mic={}\nvirt={}\nmonitor={}\nrunning={}\nsuppress={}\nhard_mode={}\nvad={}\n\
             in_gain={}\nout_gain={}\nbass={}\nmid={}\ntreble={}\nmonitor_vol={}\naccent_on={}\n",
            self.mic,
            self.virt,
            self.monitor,
            b(self.engine.is_some()),
            b(sh.suppress.load(Relaxed)),
            b(sh.hard_mode.load(Relaxed)),
            sh.vad_threshold.get(),
            sh.in_gain_db.get(),
            sh.out_gain_db.get(),
            sh.eq_bass_db.get(),
            sh.eq_mid_db.get(),
            sh.eq_treble_db.get(),
            sh.monitor_vol.get(),
            b(sh.accent_on.load(Relaxed)),
        )
    }

    fn save_settings_if_changed(&mut self) {
        let s = self.settings_string();
        if s != self.last_saved {
            settings::write(&s);
            self.last_saved = s;
        }
    }

    /// Loads saved settings; returns whether the engine was running last time.
    /// ("Hear myself" is deliberately never restored, to avoid surprise feedback.)
    fn apply_settings(&mut self) -> bool {
        let Some(text) = settings::read() else { return false };
        let sh = self.shared.clone();
        let mut was_running = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let on = v == "1";
            let f = v.parse::<f32>().ok();
            match k {
                "mic" if self.mics.iter().any(|n| n == v) && !is_cable_output(v) => self.mic = v.to_string(),
                "virt" if v.is_empty() || self.outs.iter().any(|n| n == v) => self.virt = v.to_string(),
                "monitor" if v.is_empty() || self.outs.iter().any(|n| n == v) => self.monitor = v.to_string(),
                "running" => was_running = on,
                "suppress" => sh.suppress.store(on, Relaxed),
                "hard_mode" => sh.hard_mode.store(on, Relaxed),
                "accent_on" => sh.accent_on.store(on, Relaxed),
                "vad" => if let Some(f) = f { sh.vad_threshold.set(f.clamp(0.1, 0.95)) },
                "in_gain" => if let Some(f) = f { sh.in_gain_db.set(f.clamp(-12.0, 18.0)) },
                "out_gain" => if let Some(f) = f { sh.out_gain_db.set(f.clamp(-12.0, 12.0)) },
                "bass" => if let Some(f) = f { sh.eq_bass_db.set(f.clamp(-12.0, 12.0)) },
                "mid" => if let Some(f) = f { sh.eq_mid_db.set(f.clamp(-12.0, 12.0)) },
                "treble" => if let Some(f) = f { sh.eq_treble_db.set(f.clamp(-12.0, 12.0)) },
                "monitor_vol" => if let Some(f) = f { sh.monitor_vol.set(f.clamp(0.0, 1.0)) },
                _ => {}
            }
        }
        was_running
    }
}

// ------------------------------------------------------------- UI pieces

fn toggle_row(ui: &mut egui::Ui, title: &str, hint: &str, f: &AtomicBool) {
    let mut on = f.load(Relaxed);
    if ui::setting_row(ui, title, hint, &mut on) {
        f.store(on, Relaxed);
    }
}

fn slider_row(ui: &mut egui::Ui, label: &str, v: &AtomicF32, range: std::ops::RangeInclusive<f32>, suffix: &str) {
    let mut x = v.get();
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(84.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label(ui::muted(label));
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 78.0).max(60.0);
        if ui.add(egui::Slider::new(&mut x, range).suffix(suffix).fixed_decimals(1)).changed() {
            v.set(x);
        }
    });
}

fn device_combo(ui: &mut egui::Ui, id: &str, label: &str, current: &mut String, options: &[String], allow_none: bool) -> bool {
    let mut changed = false;
    ui.label(ui::muted(label).small());
    let shown = if current.is_empty() { "None".to_string() } else { current.clone() };
    egui::ComboBox::from_id_source(id)
        .width(ui.available_width())
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if allow_none && ui.selectable_value(current, String::new(), "None").changed() {
                changed = true;
            }
            for n in options {
                if ui.selectable_value(current, n.clone(), n).changed() {
                    changed = true;
                }
            }
        });
    changed
}

fn section(title: &str) -> egui::CollapsingHeader {
    egui::CollapsingHeader::new(RichText::new(title).size(15.0))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Closing the window (X) hides it to the tray; the audio keeps running.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.save_settings_if_changed();
            tray::hide_main_window();
        }

        let running = self.engine.is_some();
        let sh = self.shared.clone();
        tray::sync_checks(&sh);

        // meters: instant attack, gentle fall
        self.in_meter = (self.in_meter * 0.85).max(level_norm(sh.in_level.get()));
        self.out_meter = (self.out_meter * 0.85).max(level_norm(sh.out_level.get()));

        let mut act = Actions::default();

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(ui::BG).inner_margin(egui::Margin::symmetric(20.0, 16.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // ---- header
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(self.logo.id(), vec2(30.0, 30.0))));
                        ui.label(RichText::new("Shush").size(24.0).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (txt, col) = if running { ("Active", ui::ACCENT) } else { ("Off", ui::MUTED) };
                            ui.label(RichText::new(txt).color(col));
                            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0, col);
                        });
                    });

                    // ---- hero: one big button
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| {
                        if ui::power_button(ui, running).clicked() {
                            act.toggle = true;
                        }
                        ui.add_space(4.0);
                        let (txt, col) = match (running, sh.suppress.load(Relaxed)) {
                            (true, true) => ("Hushing the noise", ui::TEXT),
                            (true, false) => ("Passing audio through", ui::MUTED),
                            (false, _) => ("Tap to start", ui::MUTED),
                        };
                        ui.label(RichText::new(txt).size(15.0).color(col));
                        if let Some(e) = &self.error {
                            ui.label(RichText::new(e).small().color(ui::BAD));
                        } else if let Some(w) = self.setup_issue() {
                            ui.label(RichText::new(w).small().color(ui::WARN));
                        }
                    });
                    ui.add_space(6.0);

                    // ---- the two switches that matter + meter
                    ui::card(ui, |ui| {
                        toggle_row(ui, "Noise cancellation", "Remove background noise", &sh.suppress);
                        toggle_row(ui, "Hard reduce", "Silence everything that isn't speech", &sh.hard_mode);
                        if sh.hard_mode.load(Relaxed) {
                            slider_row_plain(ui, "Sensitivity", &sh.vad_threshold, 0.1..=0.95);
                        }
                        ui.add_space(2.0);
                        ui::level_bar(ui, self.in_meter, self.out_meter);
                        ui.label(ui::muted("grey: what your mic hears   colour: what others hear").small());
                    });
                    ui.add_space(4.0);

                    // ---- collapsible details
                    section("Devices").default_open(true).show(ui, |ui| {
                        act.dev_changed |= device_combo(ui, "mic", "Microphone", &mut self.mic, &self.mics, false);
                        act.dev_changed |= device_combo(ui, "virt", "Send cleaned audio to", &mut self.virt, &self.outs, true);
                        act.dev_changed |= device_combo(ui, "mon", "Headphones for monitoring", &mut self.monitor, &self.outs, true);
                        toggle_row(ui, "Hear myself", "Use headphones to avoid feedback", &sh.monitor_on);
                        if sh.monitor_on.load(Relaxed) {
                            slider_row_plain(ui, "Volume", &sh.monitor_vol, 0.0..=1.0);
                        }
                        if ui.button("Refresh devices").clicked() {
                            act.refresh = true;
                        }
                    });

                    section("Voice tuning").show(ui, |ui| {
                        slider_row(ui, "Input gain", &sh.in_gain_db, -12.0..=18.0, " dB");
                        slider_row(ui, "Output gain", &sh.out_gain_db, -12.0..=12.0, " dB");
                        slider_row(ui, "Bass", &sh.eq_bass_db, -12.0..=12.0, " dB");
                        slider_row(ui, "Mid", &sh.eq_mid_db, -12.0..=12.0, " dB");
                        slider_row(ui, "Treble", &sh.eq_treble_db, -12.0..=12.0, " dB");
                        if ui.button("Reset EQ").clicked() {
                            sh.eq_bass_db.set(0.0);
                            sh.eq_mid_db.set(0.0);
                            sh.eq_treble_db.set(0.0);
                        }
                    });

                    section("Accent conversion (experimental)").show(ui, |ui| {
                        toggle_row(ui, "Convert my accent", "Needs the model helper running", &sh.accent_on);
                        let (txt, col) = match sh.accent_state.load(Relaxed) {
                            0 => ("Off", ui::MUTED),
                            1 => ("Helper not running: your voice passes through unchanged", ui::WARN),
                            2 => ("Buffering...", ui::WARN),
                            _ => ("Active (a real model adds about 1 s of delay)", ui::ACCENT),
                        };
                        ui.label(RichText::new(txt).small().color(col));
                    });

                    // ---- footer
                    ui.add_space(10.0);
                    ui.label(ui::muted("In Zoom, Meet or Discord, choose \"CABLE Output\" as your microphone.").small());
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(ui::muted("Hide to tray")).frame(false)).clicked() {
                            act.hide = true;
                        }
                        if ui.add(egui::Button::new(ui::muted("Quit")).frame(false)).clicked() {
                            act.quit = true;
                        }
                    });
                });
            });

        if act.refresh {
            self.refresh_devices();
            self.fix_mic();
        }
        if act.dev_changed && self.engine.is_some() {
            self.stop();
            self.start();
        }
        if act.toggle {
            if self.engine.is_some() {
                self.stop();
            } else {
                self.start();
            }
        }
        if act.hide {
            self.save_settings_if_changed();
            tray::hide_main_window();
        }
        if act.quit {
            self.quitting = true;
            self.save_settings_if_changed();
            tray::remove();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.save_settings_if_changed();

        ctx.request_repaint_after(Duration::from_millis(40)); // keep meters moving
    }
}

/// Slider without a unit suffix (0..1 style values).
fn slider_row_plain(ui: &mut egui::Ui, label: &str, v: &AtomicF32, range: std::ops::RangeInclusive<f32>) {
    let mut x = v.get();
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(84.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label(ui::muted(label));
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 60.0).max(60.0);
        if ui.add(egui::Slider::new(&mut x, range).fixed_decimals(2)).changed() {
            v.set(x);
        }
    });
}
