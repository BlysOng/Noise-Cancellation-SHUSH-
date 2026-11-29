//! Small custom egui widgets: card, switch, power button, level meter.

use super::theme::{muted, ACCENT, CARD, CARD_HI, MIC_BAR, MUTED, OFF};
use eframe::egui::{self, vec2, Align, Color32, Layout, Pos2, Rect, Response, RichText, Sense, Stroke, Ui};
use std::f32::consts::TAU;

/// Rounded, borderless panel.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(CARD)
        .rounding(12.0)
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// iOS-style switch.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    if ui.is_rect_visible(rect) {
        let radius = rect.height() / 2.0;
        ui.painter().rect_filled(rect, radius, OFF.lerp_to_gamma(ACCENT, t));
        let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle_filled(Pos2::new(cx, rect.center().y), radius - 3.0, Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Title (+ optional hint) on the left, switch on the right. Returns true when changed.
pub fn setting_row(ui: &mut Ui, title: &str, hint: &str, on: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(15.0));
            if !hint.is_empty() {
                ui.label(muted(hint).small());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle(ui, on).changed() {
                changed = true;
            }
        });
    });
    changed
}

/// The big round start/stop button.
pub fn power_button(ui: &mut Ui, running: bool) -> Response {
    let size = 84.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let c = rect.center();
    let p = ui.painter();
    let fill = match (running, resp.hovered()) {
        (true, true) => ACCENT.gamma_multiply(0.9),
        (true, false) => ACCENT,
        (false, true) => Color32::from_rgb(46, 51, 63),
        (false, false) => CARD_HI,
    };
    if running {
        p.circle_stroke(c, size / 2.0 + 5.0, Stroke::new(2.0, ACCENT.gamma_multiply(0.35)));
    }
    p.circle_filled(c, size / 2.0, fill);

    // power glyph: open ring + short bar
    let col = if running { Color32::WHITE } else { MUTED };
    let stroke = Stroke::new(3.2, col);
    let r = 16.0;
    let (a0, a1) = (-TAU / 4.0 + 0.6, -TAU / 4.0 + TAU - 0.6);
    let pts: Vec<Pos2> = (0..=32)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / 32.0);
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, stroke));
    p.line_segment([Pos2::new(c.x, c.y - r - 3.0), Pos2::new(c.x, c.y - 2.0)], stroke);

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Thin meter: grey = what the mic hears, colour = what leaves Shush.
pub fn level_bar(ui: &mut Ui, mic: f32, out: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 8.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, CARD_HI);
    for (v, col) in [(mic, MIC_BAR), (out, ACCENT)] {
        let width = rect.width() * v.clamp(0.0, 1.0);
        if width > 1.0 {
            p.rect_filled(Rect::from_min_size(rect.min, vec2(width, rect.height())), 4.0, col);
        }
    }
}
