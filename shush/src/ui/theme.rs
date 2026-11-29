//! Shush colour palette and egui theme.

use eframe::egui::{self, vec2, Color32, RichText, Stroke};

pub const BG: Color32 = Color32::from_rgb(15, 17, 21);
pub const CARD: Color32 = Color32::from_rgb(23, 26, 33);
pub const CARD_HI: Color32 = Color32::from_rgb(34, 38, 47);
pub const TEXT: Color32 = Color32::from_rgb(230, 232, 238);
pub const MUTED: Color32 = Color32::from_rgb(138, 144, 160);
pub const ACCENT: Color32 = Color32::from_rgb(25, 181, 165);
pub const WARN: Color32 = Color32::from_rgb(240, 180, 70);
pub const BAD: Color32 = Color32::from_rgb(235, 110, 110);
pub(super) const OFF: Color32 = Color32::from_rgb(62, 67, 80);
pub(super) const MIC_BAR: Color32 = Color32::from_rgb(92, 98, 114);

pub fn muted(text: &str) -> RichText {
    RichText::new(text).color(MUTED)
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = CARD_HI;
    v.faint_bg_color = CARD;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.slider_trailing_fill = true;

    let r = egui::Rounding::same(8.0);
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.rounding = r;
    for (w, fill) in [
        (&mut v.widgets.inactive, CARD_HI),
        (&mut v.widgets.hovered, Color32::from_rgb(46, 51, 63)),
        (&mut v.widgets.active, Color32::from_rgb(58, 64, 78)),
        (&mut v.widgets.open, CARD_HI),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0, TEXT);
        w.rounding = r;
        w.expansion = 0.0;
    }
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 9.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.indent = 14.0;
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(24.0));
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    });
}
