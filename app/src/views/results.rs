use std::fmt::Write as _;

use eframe::egui::{self, RichText};

use crate::model::{ControlKind, MatchResponse, Necessity, PedalOut, SettingOut};
use crate::widgets;

pub enum Action {
    None,
    NewSong,
    EditGear,
    Retry,
}

pub fn show(ui: &mut egui::Ui, r: &MatchResponse) -> Action {
    let mut action = Action::None;

    // ----- header -----
    ui.horizontal_wrapped(|ui| {
        ui.heading(&r.song.title);
        if !r.song.artist.is_empty() {
            ui.label(RichText::new(format!("by {}", r.song.artist)).size(16.0));
        }
        if !r.song.part.is_empty() {
            ui.label(RichText::new(format!("· {}", r.song.part)).weak());
        }
    });
    ui.horizontal(|ui| {
        widgets::confidence_badge(ui, r.confidence);
        ui.label(RichText::new(format!("answered by {}", r.model)).small().weak());
    });
    ui.add_space(6.0);
    ui.label(&r.tone_summary);

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("🎵 New song (keep my gear)").clicked() {
            action = Action::NewSong;
        }
        if ui.button("🎸 Change gear").clicked() {
            action = Action::EditGear;
        }
        if ui.button("📋 Copy as text").clicked() {
            ui.ctx().copy_text(as_text(r));
        }
    });

    ui.add_space(8.0);
    egui::CollapsingHeader::new(RichText::new("On the record").strong())
        .default_open(true)
        .show(ui, |ui| {
            egui::Grid::new("rig").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                rig_row(ui, "Guitar", &r.original_rig.guitar);
                rig_row(ui, "Amp", &r.original_rig.amp);
                rig_row(ui, "Pedals", &r.original_rig.pedals.join(", "));
            });
            if !r.original_rig.notes.is_empty() {
                ui.label(RichText::new(&r.original_rig.notes).weak());
            }
        });

    // ----- settings -----
    section(ui, "Your guitar");
    settings(ui, &r.guitar_settings);
    section(ui, "Your amp");
    settings(ui, &r.amp_settings);

    // ----- pedals -----
    section(ui, "Pedals");
    if r.pedals.is_empty() {
        ui.label("No pedals needed: your guitar and amp can get there on their own.");
    } else {
        ui.label(RichText::new(chain_line(&r.pedals)).monospace());
        ui.add_space(6.0);
        for p in &r.pedals {
            pedal_card(ui, p);
            ui.add_space(6.0);
        }
    }

    // ----- tips -----
    if !r.playing_tips.is_empty() {
        section(ui, "Playing tips");
        for tip in &r.playing_tips {
            ui.label(format!("•  {tip}"));
        }
    }
    if !r.caveats.is_empty() {
        section(ui, "Keep in mind");
        ui.label(&r.caveats);
    }
    if !r.warnings.is_empty() {
        ui.add_space(10.0);
        egui::CollapsingHeader::new(
            RichText::new(format!("Fixes the app made to the AI's answer ({})", r.warnings.len())).small().weak(),
        )
        .show(ui, |ui| {
            for w in &r.warnings {
                ui.label(RichText::new(w).small().weak());
            }
        });
    }
    ui.add_space(12.0);
    action
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(title).strong().size(18.0));
    ui.separator();
}

fn rig_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).weak());
    ui.label(if value.is_empty() { "—" } else { value });
    ui.end_row();
}

fn settings(ui: &mut egui::Ui, items: &[SettingOut]) {
    for s in items {
        ui.horizontal(|ui| {
            match s.kind {
                ControlKind::Knob => {
                    widgets::knob(ui, s.value.unwrap_or(s.min), s.min, s.max);
                }
                ControlKind::Switch => {
                    ui.add_space(44.0);
                }
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&s.label).strong());
                    match s.kind {
                        ControlKind::Knob => {
                            let v = s.value.unwrap_or(s.min);
                            ui.label(RichText::new(format!("{v}")).strong().size(16.0).color(widgets::AMBER));
                            ui.label(RichText::new(format!("of {}", s.max)).weak());
                        }
                        ControlKind::Switch => widgets::pill(ui, s.option.as_deref().unwrap_or("?")),
                    }
                });
                if !s.reason.is_empty() {
                    ui.label(RichText::new(&s.reason).weak());
                }
            });
        });
        ui.add_space(2.0);
    }
}

fn pedal_card(ui: &mut egui::Ui, p: &PedalOut) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{}. {}", p.position, p.category)).strong().size(16.0));
            widgets::necessity_badge(ui, p.necessity);
            if p.amp_can_cover {
                widgets::badge(ui, "YOUR AMP CAN DO THIS", egui::Color32::from_rgb(70, 110, 170));
            }
        });
        ui.label(&p.purpose);

        if let Some(owned) = &p.use_owned {
            ui.label(RichText::new(format!("✔ Use your {owned}")).strong().color(egui::Color32::from_rgb(90, 180, 110)));
        } else if !p.suggested_pedals.is_empty() {
            ui.label(format!("Good options: {}", p.suggested_pedals.join(", ")));
        }
        if !p.original_pedal.is_empty() {
            ui.label(RichText::new(format!("On the record: {}", p.original_pedal)).weak());
        }
        if !p.settings.is_empty() {
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for k in &p.settings {
                    widgets::pill(ui, &format!("{}: {}", k.name, k.setting));
                }
            });
        }
    });
}

fn pedal_name(p: &PedalOut) -> String {
    p.use_owned
        .clone()
        .or_else(|| p.suggested_pedals.first().cloned())
        .unwrap_or_else(|| p.category.clone())
}

/// "Guitar → Boss SD-1 → (Boss DD-8) → Amp". Optional pedals in brackets.
fn chain_line(pedals: &[PedalOut]) -> String {
    let mut parts = vec!["Guitar".to_owned()];
    for p in pedals {
        let name = pedal_name(p);
        parts.push(if p.necessity == Necessity::Optional { format!("({name})") } else { name });
    }
    parts.push("Amp".to_owned());
    parts.join(" → ")
}

/// Plain-text version for the clipboard.
pub fn as_text(r: &MatchResponse) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "{} — {}", r.song.title, r.song.artist);
    let _ = writeln!(s, "{}\n", r.tone_summary);
    for (title, items) in [("GUITAR", &r.guitar_settings), ("AMP", &r.amp_settings)] {
        let _ = writeln!(s, "{title}");
        for i in items {
            let v = match i.kind {
                ControlKind::Knob => format!("{}/{}", i.value.unwrap_or(i.min), i.max),
                ControlKind::Switch => i.option.clone().unwrap_or_default(),
            };
            let _ = writeln!(s, "  {}: {}", i.label, v);
        }
        s.push('\n');
    }
    if !r.pedals.is_empty() {
        let _ = writeln!(s, "PEDALS  {}", chain_line(&r.pedals));
        for p in &r.pedals {
            let settings: Vec<String> = p.settings.iter().map(|k| format!("{} {}", k.name, k.setting)).collect();
            let _ = writeln!(s, "  {}. {} ({:?}): {}  [{}]", p.position, p.category, p.necessity, pedal_name(p), settings.join(", "));
        }
    }
    s
}
