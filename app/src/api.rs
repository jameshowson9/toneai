//! Talks to the Python backend on background threads so the UI never freezes.
//!
//! Each request runs on its own thread and sends a `Reply` back through a
//! channel. The app checks the channel every frame with `poll()`.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use eframe::egui;
use reqwest::blocking::{Client, Response};
use serde::de::DeserializeOwned;

use crate::model::{GearProfile, MatchRequest, MatchResponse};

pub const DEFAULT_BACKEND: &str = "http://127.0.0.1:8000";

pub enum Reply {
    Gear(Result<(Vec<GearProfile>, Vec<GearProfile>), ApiError>),
    Match(Result<Box<MatchResponse>, ApiError>),
}

/// A failed request: a message for the user, plus whether the backend was unreachable.
#[derive(Debug)]
pub struct ApiError {
    pub message: String,
    pub offline: bool,
}

impl ApiError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), offline: false }
    }
}

pub struct Api {
    base_url: String,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
}

impl Api {
    pub fn new() -> Self {
        let base_url = std::env::var("TONEAI_BACKEND")
            .unwrap_or_else(|_| DEFAULT_BACKEND.to_owned())
            .trim_end_matches('/')
            .to_owned();
        let (tx, rx) = channel();
        Self { base_url, tx, rx }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The next finished reply, if any.
    pub fn poll(&self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }

    pub fn load_gear(&self, ctx: &egui::Context) {
        let base = self.base_url.clone();
        self.spawn(ctx, Reply::Gear, move || {
            let client = client(10)?;
            let guitars = read(client.get(format!("{base}/gear/guitars")).send(), &base)?;
            let amps = read(client.get(format!("{base}/gear/amps")).send(), &base)?;
            Ok((guitars, amps))
        });
    }

    pub fn request_match(&self, ctx: &egui::Context, req: &MatchRequest<'_>) {
        let base = self.base_url.clone();
        // Serialise now: `req` borrows from the app, and the thread outlives this call.
        let body = serde_json::to_value(req).expect("request always serialises");
        self.spawn(ctx, Reply::Match, move || {
            // Claude can take a while when it thinks hard, so allow a long timeout.
            let client = client(180)?;
            read(client.post(format!("{base}/match")).json(&body).send(), &base).map(Box::new)
        });
    }

    fn spawn<T: Send + 'static>(
        &self,
        ctx: &egui::Context,
        wrap: fn(Result<T, ApiError>) -> Reply,
        job: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
    ) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(wrap(job()));
            ctx.request_repaint(); // wake the UI so it picks up the reply
        });
    }
}

fn client(timeout_secs: u64) -> Result<Client, ApiError> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| ApiError::new(e.to_string()))
}

/// Turns an HTTP result into either the parsed body or a message a person can act on.
fn read<T: DeserializeOwned>(sent: reqwest::Result<Response>, base: &str) -> Result<T, ApiError> {
    let resp = sent.map_err(|e| {
        if e.is_connect() {
            ApiError { message: format!("Can't reach the backend at {base}. Is it running?"), offline: true }
        } else if e.is_timeout() {
            ApiError::new("The backend took too long to answer. Try again.")
        } else {
            ApiError::new(format!("Request failed: {e}"))
        }
    })?;

    let status = resp.status();
    if !status.is_success() {
        let detail = resp
            .json::<serde_json::Value>()
            .ok()
            .and_then(|v| detail_text(&v["detail"]));
        return Err(ApiError::new(
            detail.unwrap_or_else(|| format!("The backend returned an error ({status}).")),
        ));
    }
    resp.json::<T>()
        .map_err(|e| ApiError::new(format!("Couldn't read the backend's answer: {e}")))
}

/// FastAPI sends `detail` as a string for our own errors and as a list of
/// field errors when the request doesn't validate.
fn detail_text(detail: &serde_json::Value) -> Option<String> {
    match detail {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(items) => {
            let msgs: Vec<String> = items
                .iter()
                .filter_map(|i| i["msg"].as_str())
                .map(|m| m.trim_start_matches("Value error, ").to_owned())
                .collect();
            (!msgs.is_empty()).then(|| msgs.join("\n"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::detail_text;
    use serde_json::json;

    #[test]
    fn reads_fastapi_errors() {
        assert_eq!(detail_text(&json!("No API key")).unwrap(), "No API key");
        let v = json!([{"loc": ["body"], "msg": "Value error, 'Channel': a switch needs at least two positions"}]);
        assert_eq!(detail_text(&v).unwrap(), "'Channel': a switch needs at least two positions");
    }
}
