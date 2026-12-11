//! Data shapes shared with the backend. These mirror backend/toneai/models.py:
//! if you change one side, change the other.

use serde::{Deserialize, Serialize};

// ---------- gear ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ControlKind {
    #[default]
    Knob,
    Switch,
}

fn ten() -> f32 {
    10.0
}

/// One physical control on a guitar or amp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    #[serde(default)]
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: ControlKind,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "ten")]
    pub max: f32,
    #[serde(default)]
    pub options: Vec<String>,
}

impl Control {
    pub fn knob(label: &str) -> Self {
        Self {
            id: String::new(),
            label: label.to_owned(),
            kind: ControlKind::Knob,
            min: 0.0,
            max: 10.0,
            options: Vec::new(),
        }
    }

    pub fn switch(label: &str, options: &[&str]) -> Self {
        Self {
            kind: ControlKind::Switch,
            options: options.iter().map(|o| (*o).to_owned()).collect(),
            ..Self::knob(label)
        }
    }

    /// What's wrong with this control, if anything. The backend checks the same rules.
    pub fn problem(&self) -> Option<String> {
        let name = if self.label.trim().is_empty() { "A control" } else { self.label.trim() };
        if self.label.trim().is_empty() {
            return Some("Every control needs a name.".into());
        }
        match self.kind {
            ControlKind::Knob if self.max <= self.min => {
                Some(format!("{name}: the highest value must be above the lowest."))
            }
            ControlKind::Switch => {
                let filled: Vec<&str> = self
                    .options
                    .iter()
                    .map(|o| o.trim())
                    .filter(|o| !o.is_empty())
                    .collect();
                let mut unique = filled.clone();
                unique.sort_unstable();
                unique.dedup();
                if filled.len() < 2 {
                    Some(format!("{name}: a switch needs at least two positions."))
                } else if unique.len() != filled.len() {
                    Some(format!("{name}: switch positions must be different."))
                } else {
                    None
                }
            }
            ControlKind::Knob => None,
        }
    }
}

/// A guitar or amp: a layout, the model the player owns, and its controls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub model: String,
    pub controls: Vec<Control>,
}

impl GearProfile {
    /// Used until the backend's presets arrive (or if it's unreachable).
    pub fn fallback_guitar() -> Self {
        Self {
            id: "strat_sss".into(),
            name: "Strat-style: 3 single-coils, 5-way switch".into(),
            model: String::new(),
            controls: vec![
                Control::switch(
                    "Pickup selector",
                    &["Bridge", "Bridge + Middle", "Middle", "Middle + Neck", "Neck"],
                ),
                Control::knob("Volume"),
                Control::knob("Tone 1 (neck)"),
                Control::knob("Tone 2 (middle)"),
            ],
        }
    }

    pub fn fallback_amp() -> Self {
        Self {
            id: "practice_3band".into(),
            name: "Practice amp: Gain, Volume, 3-band EQ, Reverb".into(),
            model: String::new(),
            controls: ["Gain", "Volume", "Bass", "Middle", "Treble", "Reverb"]
                .iter()
                .map(|l| Control::knob(l))
                .collect(),
        }
    }

    pub fn custom(kind: &str) -> Self {
        Self {
            id: "custom".into(),
            name: format!("Custom {kind}"),
            model: String::new(),
            controls: vec![Control::knob("Volume")],
        }
    }

    /// The first problem found, if any.
    pub fn problem(&self) -> Option<String> {
        if self.controls.is_empty() {
            return Some("Add at least one control.".into());
        }
        if self.controls.len() > 20 {
            return Some("That's more than 20 controls. Keep the ones that shape the tone.".into());
        }
        self.controls.iter().find_map(Control::problem)
    }

    /// The model if the player typed one, otherwise the layout name.
    pub fn display_name(&self) -> &str {
        if self.model.trim().is_empty() { &self.name } else { self.model.trim() }
    }
}

// ---------- request ----------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SongQuery {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub part: String,
}

#[derive(Serialize)]
pub struct MatchRequest<'a> {
    pub song: &'a SongQuery,
    pub guitar: &'a GearProfile,
    pub amp: &'a GearProfile,
    pub owned_pedals: Vec<String>,
}

// ---------- response ----------

#[derive(Clone, Debug, Deserialize)]
pub struct SettingOut {
    #[allow(dead_code)] // not shown yet; useful if you later link results back to the editor
    pub control_id: String,
    pub label: String,
    pub kind: ControlKind,
    pub value: Option<f32>,
    pub option: Option<String>,
    pub min: f32,
    pub max: f32,
    #[serde(default)]
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PedalKnob {
    pub name: String,
    pub setting: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Necessity {
    Required,
    Recommended,
    Optional,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PedalOut {
    pub position: u32,
    pub category: String,
    pub necessity: Necessity,
    pub purpose: String,
    pub original_pedal: String,
    pub suggested_pedals: Vec<String>,
    pub use_owned: Option<String>,
    pub amp_can_cover: bool,
    pub settings: Vec<PedalKnob>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OriginalRig {
    pub guitar: String,
    pub amp: String,
    pub pedals: Vec<String>,
    pub notes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MatchResponse {
    pub song: SongQuery,
    pub tone_summary: String,
    pub original_rig: OriginalRig,
    pub confidence: Confidence,
    pub guitar_settings: Vec<SettingOut>,
    pub amp_settings: Vec<SettingOut>,
    pub pedals: Vec<PedalOut>,
    pub playing_tips: Vec<String>,
    pub caveats: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    pub model: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/sample_response.json is written by the backend's test suite,
    /// so this fails if the two sides drift apart.
    #[test]
    fn parses_backend_sample() {
        let r: MatchResponse =
            serde_json::from_str(include_str!("../tests/sample_response.json")).unwrap();
        assert_eq!(r.model, "mock");
        assert!(!r.guitar_settings.is_empty());
        assert_eq!(r.pedals[0].necessity, Necessity::Required);
    }

    #[test]
    fn gear_problems_are_caught() {
        let mut amp = GearProfile::fallback_amp();
        assert!(amp.problem().is_none());
        amp.controls.push(Control::switch("Channel", &["Clean", ""]));
        assert!(amp.problem().unwrap().contains("two positions"));
        amp.controls.pop();
        amp.controls.push(Control::switch("Channel", &["Clean", "Clean"]));
        assert!(amp.problem().unwrap().contains("different"));
    }
}
