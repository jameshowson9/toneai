//! App state and the step-by-step flow: Song → Guitar → Amp → Pedals → Results.

use std::time::Instant;

use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};

use crate::api::{Api, Reply};
use crate::model::{GearProfile, MatchRequest, MatchResponse, SongQuery};
use crate::views::{self, results::Action};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Song,
    Guitar,
    Amp,
    Pedals,
    Results,
}

impl Step {
    const ALL: [Step; 5] = [Step::Song, Step::Guitar, Step::Amp, Step::Pedals, Step::Results];

    fn title(self) -> &'static str {
        match self {
            Step::Song => "1 Song",
            Step::Guitar => "2 Guitar",
            Step::Amp => "3 Amp",
            Step::Pedals => "4 Pedals",
            Step::Results => "5 Your tone",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

pub enum GearState {
    Loading,
    Ready,
    Failed(String),
}

enum MatchState {
    Idle,
    Waiting(Instant),
    Done(Box<MatchResponse>),
    Failed(String),
}

/// What's remembered between launches.
#[derive(Serialize, Deserialize)]
struct Saved {
    song: SongQuery,
    guitar: GearProfile,
    amp: GearProfile,
    owned_pedals: String,
}

pub struct ToneApp {
    api: Api,
    step: Step,
    song: SongQuery,
    guitar: GearProfile,
    amp: GearProfile,
    owned_pedals: String,
    guitar_presets: Vec<GearProfile>,
    amp_presets: Vec<GearProfile>,
    gear_state: GearState,
    match_state: MatchState,
    restored: bool,              // true if gear came from a previous session
    backend_online: Option<bool>, // None until the first reply
}

impl ToneApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let saved: Option<Saved> = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY));
        let restored = saved.is_some();
        let saved = saved.unwrap_or(Saved {
            song: SongQuery::default(),
            guitar: GearProfile::fallback_guitar(),
            amp: GearProfile::fallback_amp(),
            owned_pedals: String::new(),
        });

        let api = Api::new();
        api.load_gear(&cc.egui_ctx);

        Self {
            api,
            step: Step::Song,
            song: saved.song,
            guitar: saved.guitar,
            amp: saved.amp,
            owned_pedals: saved.owned_pedals,
            guitar_presets: Vec::new(),
            amp_presets: Vec::new(),
            gear_state: GearState::Loading,
            match_state: MatchState::Idle,
            restored,
            backend_online: None,
        }
    }

    fn handle_replies(&mut self) {
        while let Some(reply) = self.api.poll() {
            self.backend_online = Some(match &reply {
                Reply::Gear(Err(e)) | Reply::Match(Err(e)) => !e.offline,
                _ => true,
            });
            match reply {
                Reply::Gear(Ok((guitars, amps))) => {
                    // First launch: start from the backend's first preset.
                    if !self.restored {
                        if let Some(g) = guitars.first() {
                            self.guitar = g.clone();
                        }
                        if let Some(a) = amps.first() {
                            self.amp = a.clone();
                        }
                    }
                    self.guitar_presets = guitars;
                    self.amp_presets = amps;
                    self.gear_state = GearState::Ready;
                }
                Reply::Gear(Err(e)) => self.gear_state = GearState::Failed(e.message),
                Reply::Match(Ok(r)) => self.match_state = MatchState::Done(r),
                Reply::Match(Err(e)) => self.match_state = MatchState::Failed(e.message),
            }
        }
    }

    /// Why the user can't move on from the current step yet, if anything.
    fn blocker(&self) -> Option<String> {
        match self.step {
            Step::Song => views::song::problem(&self.song),
            Step::Guitar => self.guitar.problem(),
            Step::Amp => self.amp.problem(),
            Step::Pedals | Step::Results => None,
        }
    }

    fn can_visit(&self, step: Step) -> bool {
        // Earlier steps are always reachable; later ones only if everything before is valid.
        step.index() <= self.step.index()
            || (views::song::problem(&self.song).is_none()
                && self.guitar.problem().is_none()
                && self.amp.problem().is_none()
                && (step != Step::Results || !matches!(self.match_state, MatchState::Idle)))
    }

    fn start_match(&mut self, ctx: &egui::Context) {
        let req = MatchRequest {
            song: &self.song,
            guitar: &self.guitar,
            amp: &self.amp,
            owned_pedals: views::pedals::parse(&self.owned_pedals),
        };
        self.api.request_match(ctx, &req);
        self.match_state = MatchState::Waiting(Instant::now());
        self.step = Step::Results;
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("ToneAI").strong().size(20.0));
            ui.add_space(16.0);
            for step in Step::ALL {
                let enabled = self.can_visit(step);
                let label = egui::Button::selectable(self.step == step, step.title());
                if ui.add_enabled(enabled, label).clicked() {
                    self.step = step;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (color, status) = match self.backend_online {
                    Some(true) => (egui::Color32::from_rgb(70, 160, 90), "connected"),
                    None => (ui.visuals().weak_text_color(), "connecting"),
                    Some(false) => (ui.visuals().error_fg_color, "offline"),
                };
                ui.label(RichText::new(format!("● backend {status}")).small().color(color))
                    .on_hover_text(self.api.base_url());
            });
        });
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        let blocker = self.blocker();
        ui.horizontal(|ui| {
            if self.step != Step::Song && self.step != Step::Results && ui.button("← Back").clicked() {
                self.step = Step::ALL[self.step.index() - 1];
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let waiting = matches!(self.match_state, MatchState::Waiting(_));
                match self.step {
                    Step::Pedals => {
                        let go = egui::Button::new(RichText::new("Match my tone  🎸").strong());
                        if ui.add_enabled(!waiting, go).clicked() {
                            self.start_match(ui.ctx());
                        }
                    }
                    Step::Results => {}
                    _ => {
                        if ui.add_enabled(blocker.is_none(), egui::Button::new("Next →")).clicked() {
                            self.step = Step::ALL[self.step.index() + 1];
                        }
                    }
                }
                if let Some(msg) = &blocker {
                    ui.colored_label(ui.visuals().warn_fg_color, msg);
                }
            });
        });
    }

    fn results(&mut self, ui: &mut egui::Ui) {
        let action = match &self.match_state {
            MatchState::Idle => {
                ui.label("Fill in the steps, then press “Match my tone”.");
                Action::None
            }
            MatchState::Waiting(since) => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Spinner::new().size(36.0));
                    ui.add_space(8.0);
                    ui.label(format!("Working out the tone for “{}”…", self.song.title.trim()));
                    ui.label(RichText::new(format!("{}s · this can take up to a minute", since.elapsed().as_secs())).weak());
                });
                Action::None
            }
            MatchState::Failed(err) => {
                ui.colored_label(ui.visuals().error_fg_color, err);
                ui.add_space(8.0);
                let mut a = Action::None;
                ui.horizontal(|ui| {
                    if ui.button("Try again").clicked() {
                        a = Action::Retry;
                    }
                    if ui.button("Change gear").clicked() {
                        a = Action::EditGear;
                    }
                });
                a
            }
            MatchState::Done(r) => views::results::show(ui, r),
        };

        match action {
            Action::None => {}
            Action::NewSong => {
                self.song = SongQuery::default();
                self.match_state = MatchState::Idle;
                self.step = Step::Song;
            }
            Action::EditGear => self.step = Step::Guitar,
            Action::Retry => self.start_match(ui.ctx()),
        }
    }
}

impl eframe::App for ToneApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_replies();

        egui::Panel::top("steps").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("nav").show(ui, |ui| {
            ui.add_space(6.0);
            self.bottom_bar(ui);
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(8.0);
                match self.step {
                    Step::Song => views::song::show(ui, &mut self.song),
                    Step::Guitar => {
                        let step = views::gear::GearStep {
                            kind: "guitar",
                            heading: "What guitar are you playing?",
                            model_hint: "e.g. Squier Affinity Strat",
                            presets: &self.guitar_presets,
                            state: &self.gear_state,
                        };
                        if views::gear::show(ui, step, &mut self.guitar) {
                            self.gear_state = GearState::Loading;
                            self.api.load_gear(ui.ctx());
                        }
                    }
                    Step::Amp => {
                        let step = views::gear::GearStep {
                            kind: "amp",
                            heading: "What amp are you playing through?",
                            model_hint: "e.g. Boss Katana-50",
                            presets: &self.amp_presets,
                            state: &self.gear_state,
                        };
                        if views::gear::show(ui, step, &mut self.amp) {
                            self.gear_state = GearState::Loading;
                            self.api.load_gear(ui.ctx());
                        }
                    }
                    Step::Pedals => {
                        views::pedals::show(ui, &mut self.owned_pedals, &self.song, &self.guitar, &self.amp)
                    }
                    Step::Results => self.results(ui),
                }
            });
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            song: self.song.clone(),
            guitar: self.guitar.clone(),
            amp: self.amp.clone(),
            owned_pedals: self.owned_pedals.clone(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}
