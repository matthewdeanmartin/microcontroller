//! Short run receipts are independent of the engine mutex. The worker persists
//! a start record before any tool, then commits the outcome with the journal.
use crate::{
    access::{digest, token},
    clip,
    engine::Job,
    state::{now, State},
    Scope,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const KEEP: usize = 16;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Receipt {
    pub id: String,
    fingerprint: String,
    pub scope: Scope,
    pub phase: String,
    pub title: String,
    pub detail: String,
    pub at: u64,
    pub ended: u64,
    pub answer: String,
    pub spent: u64,
}
impl Receipt {
    pub fn new(id: String, job: &Job, title: &str) -> Result<Self, String> {
        let id = if id.is_empty() {
            token()?[..32].to_string()
        } else {
            id
        };
        if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Expected a 32-digit hexadecimal request ID".into());
        }
        let fingerprint = digest(&serde_json::to_string(job).map_err(|_| "Invalid job")?);
        Ok(Self {
            id,
            fingerprint,
            scope: job.scope,
            phase: "queued".into(),
            title: title.into(),
            at: now(),
            ended: 0,
            detail: "Waiting for worker".into(),
            answer: String::new(),
            spent: 0,
        })
    }
    pub fn active(&self) -> bool {
        matches!(self.phase.as_str(), "queued" | "running")
    }
    pub fn public(&self) -> Value {
        json!({"id":self.id,"scope":self.scope,"phase":self.phase,"title":self.title,"detail":self.detail,"started":self.at,"finished":self.ended,"answer":self.answer,"spent_nano":self.spent})
    }
    fn finish(&mut self, result: &Result<String, String>, spent: u64) {
        self.spent = spent;
        self.ended = now();
        match result {
            Ok(text) => {
                self.phase = "completed".into();
                self.detail = "Saved to journal".into();
                self.answer = clip(text, 2400);
            }
            Err(reason) => {
                self.phase = "failed".into();
                self.detail = clip(reason, 320);
                self.answer.clear();
            }
        }
    }
}
pub type Book = Arc<Mutex<Vec<Receipt>>>;

pub fn restore(state: &mut State) -> Book {
    for r in &mut state.receipts {
        if r.active() {
            r.phase = "interrupted".into();
            r.detail = "Restarted before completion. Not retried.".into();
        }
    }
    Arc::new(Mutex::new(state.receipts.clone()))
}
pub fn duplicate(records: &[Receipt], next: &Receipt) -> Result<Option<Value>, String> {
    if let Some(r) = records.iter().find(|r| r.id == next.id) {
        if r.fingerprint != next.fingerprint {
            return Err("That ID already belongs to a different run".into());
        }
        return Ok(Some(r.public()));
    }
    if let Some(r) = records.iter().find(|r| r.active()) {
        return if r.fingerprint == next.fingerprint {
            Ok(Some(r.public()))
        } else {
            Err("Another run is active. Wait for it to finish.".into())
        };
    }
    Ok(None)
}
#[derive(Clone)]
pub struct Monitor {
    pub book: Book,
    pub id: String,
}
impl Monitor {
    fn update(&self, change: impl FnOnce(&mut Receipt)) -> Receipt {
        let mut rows = self.book.lock().unwrap_or_else(|e| e.into_inner());
        let r = rows
            .iter_mut()
            .find(|r| r.id == self.id)
            .expect("active receipt");
        change(r);
        r.clone()
    }
    pub fn begin(&self, state: &mut State) {
        let row = self.update(|r| {
            r.phase = "running".into();
            r.detail = "Preparing tools".into();
        });
        state.receipts.insert(0, row);
        state.receipts.truncate(KEEP);
    }
    pub fn progress(&self, detail: &str) {
        self.update(|r| r.detail = detail.to_string());
    }
    pub fn persist(&self, state: &mut State, result: &Result<String, String>, spent: u64) {
        if let Some(r) = state.receipts.iter_mut().find(|r| r.id == self.id) {
            r.finish(result, spent);
        }
    }
    pub fn publish(&self, state: &State, outcome: &Result<String, String>) {
        self.update(|r| {
            if let Some(saved) = state.receipts.iter().find(|s| s.id == r.id && !s.active()) {
                *r = saved.clone();
            } else {
                r.finish(outcome, 0);
            }
        });
        self.book
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .truncate(KEEP);
    }
}
