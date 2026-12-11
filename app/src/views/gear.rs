//! The guitar and amp steps. Both use the same editor: pick the closest
//! layout, then make the list of controls match your gear exactly.

use eframe::egui::{self, RichText};

use crate::app::GearState;
use crate::model::{Control, ControlKind, GearProfile};

pub struct GearStep<'a> {
    pub kind: &'static str, // "guitar" or "amp"
    pub heading: &'static str,
    pub model_hint: &'static str,
    pub presets: &'a [GearProfile],
    pub state: &'a GearState,
}

/// Returns true if the user asked to retry loading presets.
pub fn show(ui: &mut egui::Ui, step: GearStep<'_>, profile: &mut GearProfile) -> bool {
    let mut retry = false;
    ui.heading(step.heading);
    ui.add_space(4.0);

    match step.state {
        GearState::Loading => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading preset layouts…");
            });
        }
        GearState::Failed(err) => {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Couldn't load presets: {err}"));
            ui.horizontal(|ui| {
                ui.label("You can still describe your gear by hand below.");
                retry = ui.button("Retry").clicked();
            });
        }
        GearState::Ready => {}
    }
    ui.add_space(8.0);

    egui::Grid::new(("gear_head", step.kind)).num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
        ui.label(RichText::new("Closest layout").strong());
        layout_picker(ui, &step, profile);
        ui.end_row();

        ui.label(RichText::new(format!("Your {}", step.kind)).strong());
        ui.add(egui::TextEdit::singleline(&mut profile.model).hint_text(step.model_hint).desired_width(320.0));
        ui.end_row();
    });

    ui.add_space(12.0);
    ui.label(RichText::new("Controls").strong().size(16.0));
    ui.label(
        RichText::new(format!(
            "Make this list match the knobs and switches on your {}. The AI can only set what's listed here.",
            step.kind
        ))
        .weak(),
    );
    ui.add_space(6.0);
    controls_editor(ui, step.kind, &mut profile.controls);
    retry
}

fn layout_picker(ui: &mut egui::Ui, step: &GearStep<'_>, profile: &mut GearProfile) {
    let mut chosen: Option<GearProfile> = None;
    egui::ComboBox::from_id_salt(("layout", step.kind))
        .width(320.0)
        .height(480.0) // tall enough to show every preset plus "Custom"
        .selected_text(&profile.name)
        .show_ui(ui, |ui| {
            for preset in step.presets {
                if ui.selectable_label(preset.id == profile.id, &preset.name).clicked() {
                    chosen = Some(preset.clone());
                }
            }
            ui.separator();
            if ui.selectable_label(profile.id == "custom", "Custom: start from scratch").clicked() {
                chosen = Some(GearProfile::custom(step.kind));
            }
        });

    if let Some(mut new) = chosen {
        // Keep the model the user typed unless the preset is a specific model.
        if new.model.is_empty() {
            new.model = std::mem::take(&mut profile.model);
        }
        *profile = new;
    }
}

fn controls_editor(ui: &mut egui::Ui, kind: &str, controls: &mut Vec<Control>) {
    let mut remove: Option<usize> = None;

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width().min(680.0));

        for (i, c) in controls.iter_mut().enumerate() {
            ui.push_id((kind, i), |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 22.0], egui::TextEdit::singleline(&mut c.label).hint_text("name, e.g. Treble"));

                    let before = c.kind;
                    egui::ComboBox::from_id_salt((kind, "kind", i))
                        .width(80.0)
                        .selected_text(match c.kind {
                            ControlKind::Knob => "Knob",
                            ControlKind::Switch => "Switch",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut c.kind, ControlKind::Knob, "Knob");
                            ui.selectable_value(&mut c.kind, ControlKind::Switch, "Switch");
                        });
                    // A new switch needs somewhere to type its positions.
                    if before != c.kind && c.kind == ControlKind::Switch {
                        c.options.resize(c.options.len().max(2), String::new());
                    }

                    match c.kind {
                        ControlKind::Knob => {
                            ui.label("from");
                            ui.add(egui::DragValue::new(&mut c.min).speed(0.5).range(-12.0..=c.max - 0.5));
                            ui.label("to");
                            ui.add(egui::DragValue::new(&mut c.max).speed(0.5).range(c.min + 0.5..=12.0));
                        }
                        ControlKind::Switch => {
                            ui.label(RichText::new(format!("{} positions", c.options.len())).weak());
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Remove this control").clicked() {
                            remove = Some(i);
                        }
                    });
                });

                if c.kind == ControlKind::Switch {
                    ui.indent("positions", |ui| switch_positions(ui, &mut c.options));
                }
            });
            ui.add_space(4.0);
        }

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("+ Add knob").clicked() {
                controls.push(Control::knob(""));
            }
            if ui.button("+ Add switch").clicked() {
                controls.push(Control::switch("", &["", ""]));
            }
        });
    });

    if let Some(i) = remove {
        controls.remove(i);
    }
}

fn switch_positions(ui: &mut egui::Ui, options: &mut Vec<String>) {
    let mut remove: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (i, opt) in options.iter_mut().enumerate() {
            ui.add_sized([120.0, 20.0], egui::TextEdit::singleline(opt).hint_text("position"));
            // Validation catches a switch left with fewer than two positions.
            if ui.small_button("−").on_hover_text("Remove position").clicked() {
                remove = Some(i);
            }
            ui.add_space(6.0);
        }
        if ui.small_button("+ position").clicked() {
            options.push(String::new());
        }
    });
    if let Some(i) = remove {
        options.remove(i);
    }
}
