use chrono::{Local, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

pub const SOURCES: [&str; 6] = [
    "Desk",
    "Tsuku",
    "HouseMetrics",
    "SRE",
    "Neonleaf",
    "Home Mail",
];
#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub room: String,
    pub muted: bool,
    pub volume: i32,
    pub from: u32,
    pub until: u32,
    pub voices: HashMap<String, String>,
}
impl Settings {
    pub fn initial(names: &[String]) -> Self {
        Self {
            room: "Study".into(),
            muted: false,
            volume: 60,
            from: 22,
            until: 8,
            voices: SOURCES
                .iter()
                .enumerate()
                .map(|(i, s)| (s.to_string(), names[i % names.len()].clone()))
                .collect(),
        }
    }
    pub fn validate(&self, names: &[String]) -> bool {
        !self.room.trim().is_empty()
            && self.room.len() <= 40
            && !self.room.chars().any(char::is_control)
            && (1..=100).contains(&self.volume)
            && self.from < 24
            && self.until < 24
            && self.voices.len() == SOURCES.len()
            && SOURCES
                .iter()
                .all(|s| self.voices.get(*s).is_some_and(|n| names.contains(n)))
    }
    pub fn quiet(&self, h: u32) -> bool {
        if self.from <= self.until {
            (self.from..self.until).contains(&h)
        } else {
            h >= self.from || h < self.until
        }
    }
}
#[derive(Serialize, Clone)]
pub struct Line {
    pub id: u64,
    pub time: i64,
    pub source: String,
    pub voice: String,
    pub text: String,
    pub status: &'static str,
    pub priority: bool,
    #[serde(skip)]
    pub preview: bool,
    #[serde(skip)]
    pub at: Instant,
}
pub struct Queue {
    pub settings: Settings,
    pub names: Vec<String>,
    pub history: VecDeque<Line>,
    next: u64,
    pub cancel: u64,
}
impl Queue {
    pub fn new(settings: Settings, names: Vec<String>) -> Self {
        Self {
            settings,
            names,
            history: VecDeque::new(),
            next: Local::now().timestamp_millis() as u64,
            cancel: 0,
        }
    }
    pub fn stop(&mut self) {
        self.cancel += 1;
        for l in &mut self.history {
            if matches!(l.status, "queued" | "speaking") {
                l.status = "stopped";
            }
        }
    }
    pub fn submit(
        &mut self,
        source: &str,
        text: &str,
        priority: bool,
        preview: bool,
        h: u32,
    ) -> Result<Line, &'static str> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 240 || text.chars().any(char::is_control) {
            return Err("Use one line of 1 to 240 characters.");
        }
        let compact: String = text
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .flat_map(char::to_lowercase)
            .collect();
        if compact.contains("hiesp") || compact.contains("heyesp") {
            return Err("Please omit the microphone wake phrase.");
        }
        let voice = self
            .settings
            .voices
            .get(source)
            .ok_or("Unknown voice profile.")?
            .clone();
        let mut count = 0;
        for l in self
            .history
            .iter()
            .filter(|l| l.source == source && l.at.elapsed() < Duration::from_secs(60))
        {
            if l.text == text
                && l.preview == preview
                && l.at.elapsed() < Duration::from_secs(8)
                && !matches!(l.status, "stopped" | "failed" | "muted" | "quiet")
            {
                return Ok(l.clone());
            }
            count += 1;
        }
        if count >= 10 || self.history.iter().filter(|l| l.status == "queued").count() >= 8 {
            return Err("Queue busy. Please wait.");
        }
        let status = if self.settings.muted {
            "muted"
        } else if !preview && self.settings.quiet(h) {
            "quiet"
        } else {
            "queued"
        };
        self.next += 1;
        let line = Line {
            id: self.next,
            time: Local::now().timestamp(),
            source: source.into(),
            voice,
            text: text.into(),
            status,
            priority,
            at: Instant::now(),
            preview,
        };
        if self.history.len() >= 48 {
            if let Some(i) = self
                .history
                .iter()
                .rposition(|l| !matches!(l.status, "queued" | "speaking"))
            {
                self.history.remove(i);
            }
        }
        self.history.push_front(line.clone());
        Ok(line)
    }
    pub fn take(&mut self) -> Option<(Line, u64, i32, usize)> {
        let h = Local::now().hour();
        for l in &mut self.history {
            if l.status == "queued" {
                if self.settings.muted {
                    l.status = "muted"
                } else if !l.preview && self.settings.quiet(h) {
                    l.status = "quiet"
                } else if l.at.elapsed() > Duration::from_secs(90) {
                    l.status = "expired"
                }
            }
        }
        let item = self
            .history
            .iter_mut()
            .rev()
            .filter(|l| l.status == "queued")
            .min_by_key(|l| !l.priority)?;
        let index = self.names.iter().position(|n| n == &item.voice)?;
        item.status = "speaking";
        Some((item.clone(), self.cancel, self.settings.volume, index))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn q() -> Queue {
        let names = vec!["David".to_string(), "Zira".to_string()];
        let mut s = Settings::initial(&names);
        s.from = 0;
        s.until = 0;
        Queue::new(s, names)
    }
    #[test]
    fn quiet_boundaries() {
        let mut q = q();
        q.settings.from = 22;
        q.settings.until = 8;
        for (h, s) in [(22, "quiet"), (7, "quiet"), (8, "queued"), (21, "queued")] {
            assert_eq!(
                q.submit("SRE", &format!("check {h}"), true, false, h)
                    .unwrap()
                    .status,
                s
            );
        }
        assert_eq!(
            q.submit("Desk", "check", false, true, 23).unwrap().status,
            "queued"
        );
        q.settings.muted = true;
        assert_eq!(
            q.submit("Desk", "check 2", false, true, 23).unwrap().status,
            "muted"
        );
    }
    #[test]
    fn fifo_priority_and_cancel() {
        let mut q = q();
        for (text, p) in [
            ("first", false),
            ("second", false),
            ("third", true),
            ("third", true),
        ] {
            q.submit("Desk", text, p, false, 10).unwrap();
        }
        assert_eq!(q.history.len(), 3);
        assert_eq!(q.take().unwrap().0.text, "third");
        assert_eq!(q.take().unwrap().0.text, "first");
        q.stop();
        assert!(q.take().is_none());
    }
    #[test]
    fn limits() {
        let mut q = q();
        for text in ["Hi, E.S.P.", "hey esp", "a\nb", "", "\t"] {
            assert!(q.submit("Desk", text, false, false, 0).is_err())
        }
        for i in 0..8 {
            q.submit("Tsuku", &i.to_string(), false, false, 10).unwrap();
        }
        assert!(q.submit("Tsuku", "nine", false, false, 10).is_err());
    }
}
