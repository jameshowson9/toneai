//! Small custom widgets: a knob dial and coloured badges.

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, Vec2};

use crate::model::{Confidence, Necessity};

pub const AMBER: Color32 = Color32::from_rgb(232, 160, 48);
const RED: Color32 = Color32::from_rgb(204, 72, 60);
const GREEN: Color32 = Color32::from_rgb(70, 160, 90);
const GREY: Color32 = Color32::from_rgb(120, 120, 125);

/// Draws an amp-style knob: the arc runs from 7 o'clock (min) to 5 o'clock (max).
pub fn knob(ui: &mut egui::Ui, value: f32, min: f32, max: f32) -> egui::Response {
    let size = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter();
    let center = rect.center();
    let radius = size / 2.0 - 4.0;
    let visuals = ui.visuals();

    let t = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
    let start = 135f32.to_radians(); // screen y points down, so this is bottom-left
    let sweep = 270f32.to_radians();
    let point = |angle: f32, r: f32| center + Vec2::angled(angle) * r;

    // Track, then the filled part of the arc up to the value.
    let track: Vec<Pos2> = (0..=40).map(|i| point(start + sweep * i as f32 / 40.0, radius + 2.5)).collect();
    painter.add(egui::Shape::line(track, Stroke::new(2.0, visuals.widgets.inactive.bg_fill)));
    let steps = (40.0 * t).ceil().max(1.0) as usize;
    let filled: Vec<Pos2> = (0..=steps)
        .map(|i| point(start + sweep * t * i as f32 / steps as f32, radius + 2.5))
        .collect();
    painter.add(egui::Shape::line(filled, Stroke::new(2.5, AMBER)));

    // Knob body and pointer.
    painter.circle(center, radius - 2.0, visuals.extreme_bg_color, Stroke::new(1.0, visuals.weak_text_color()));
    let angle = start + sweep * t;
    painter.line_segment(
        [point(angle, radius * 0.25), point(angle, radius - 3.0)],
        Stroke::new(3.0, visuals.strong_text_color()),
    );
    response
}

/// A small filled label, like a tag.
pub fn badge(ui: &mut egui::Ui, text: &str, fill: Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().strong().color(Color32::WHITE));
        });
}

pub fn necessity_badge(ui: &mut egui::Ui, n: Necessity) {
    match n {
        Necessity::Required => badge(ui, "REQUIRED", RED),
        Necessity::Recommended => badge(ui, "RECOMMENDED", AMBER),
        Necessity::Optional => badge(ui, "OPTIONAL", GREY),
    }
}

pub fn confidence_badge(ui: &mut egui::Ui, c: Confidence) {
    match c {
        Confidence::High => badge(ui, "HIGH CONFIDENCE", GREEN),
        Confidence::Medium => badge(ui, "MEDIUM CONFIDENCE", AMBER),
        Confidence::Low => badge(ui, "LOW CONFIDENCE", RED),
    }
}

/// A pill for a switch position or a pedal setting.
pub fn pill(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(Stroke::new(1.0, ui.visuals().weak_text_color()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).strong());
        });
}
