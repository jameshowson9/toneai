//! ToneAI: tell it a song, your guitar and your amp, and it tells you
//! how to set them, plus which pedals you need.
//!
//! The backend (../backend) must be running. Point the app at it with the
//! TONEAI_BACKEND environment variable (default http://127.0.0.1:8000).

mod api;
mod app;
mod model;
mod views;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ToneAI")
            .with_inner_size([920.0, 760.0])
            .with_min_inner_size([640.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("ToneAI", options, Box::new(|cc| Ok(Box::new(app::ToneApp::new(cc)))))
}
