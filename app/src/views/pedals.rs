use eframe::egui::{self, RichText};

use crate::model::{GearProfile, SongQuery};

/// Optional step: pedals the player already owns, plus a summary before matching.
pub fn show(ui: &mut egui::Ui, owned: &mut String, song: &SongQuery, guitar: &GearProfile, amp: &GearProfile) {
    ui.heading("Any pedals already?");
    ui.label("List pedals you own, one per line. ToneAI will use them where they fit before suggesting new ones.");
    ui.add_space(8.0);
    ui.add(
        egui::TextEdit::multiline(owned)
            .hint_text("e.g.\nBoss DS-1\nTC Electronic Hall of Fame")
            .desired_rows(5)
            .desired_width(360.0),
    );
    ui.label(RichText::new("Leave it empty if you don't have any.").weak());

    ui.add_space(16.0);
    ui.label(RichText::new("Ready to match").strong().size(16.0));
    egui::Grid::new("summary").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(RichText::new("Song").weak());
        let mut s = song.title.trim().to_owned();
        if !song.artist.trim().is_empty() {
            s += &format!(" by {}", song.artist.trim());
        }
        if !song.part.trim().is_empty() {
            s += &format!(" ({})", song.part.trim());
        }
        ui.label(s);
        ui.end_row();
        ui.label(RichText::new("Guitar").weak());
        ui.label(guitar.display_name());
        ui.end_row();
        ui.label(RichText::new("Amp").weak());
        ui.label(amp.display_name());
        ui.end_row();
    });
}

pub fn parse(owned: &str) -> Vec<String> {
    owned.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect()
}
