use eframe::egui::{self, RichText};

use crate::model::SongQuery;

const PARTS: [&str; 6] = ["Main riff", "Intro", "Verse", "Chorus", "Solo", "Clean part"];

pub fn show(ui: &mut egui::Ui, song: &mut SongQuery) {
    ui.heading("Which song?");
    ui.label("Name the song and, if you like, the part whose tone you're after.");
    ui.add_space(12.0);

    egui::Grid::new("song_form").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
        ui.label(RichText::new("Song").strong());
        ui.add(egui::TextEdit::singleline(&mut song.title).hint_text("e.g. Sunshine of Your Love").desired_width(320.0));
        ui.end_row();

        ui.label(RichText::new("Artist").strong());
        ui.add(egui::TextEdit::singleline(&mut song.artist).hint_text("e.g. Cream").desired_width(320.0));
        ui.end_row();

        ui.label(RichText::new("Part").strong());
        ui.add(egui::TextEdit::singleline(&mut song.part).hint_text("optional, e.g. the solo").desired_width(320.0));
        ui.end_row();

        ui.label("");
        ui.horizontal_wrapped(|ui| {
            for part in PARTS {
                if ui.selectable_label(song.part.eq_ignore_ascii_case(part), part).clicked() {
                    song.part = part.to_owned();
                }
            }
        });
        ui.end_row();
    });

    ui.add_space(8.0);
    ui.label(RichText::new("Adding the artist helps when several songs share a title.").weak());
}

pub fn problem(song: &SongQuery) -> Option<String> {
    song.title.trim().is_empty().then(|| "Enter a song title.".to_owned())
}
