//! Source-level desktop app SDK. Apps are trusted Rust compiled into the host.
//! The host owns windows and runs each data request off the render thread.
use crate::{
    desk::{Board, Resources},
    protocol::{Disk, Row},
    transport::Result,
};

pub trait Data {
    fn volume(&self, path: &str) -> Result<Disk>;
    fn entries(&self, path: &str) -> Result<Vec<Row>>;
    fn system(&self) -> Result<Resources>;
    fn text(&self, path: &str) -> Result<String>;
}
impl Data for Board {
    fn volume(&self, path: &str) -> Result<Disk> {
        self.disk(path)
    }
    fn entries(&self, path: &str) -> Result<Vec<Row>> {
        self.list(path)
    }
    fn system(&self) -> Result<Resources> {
        self.resources()
    }
    fn text(&self, path: &str) -> Result<String> {
        self.read(path)
    }
}

pub struct Screen {
    pub title: String,
    pub rows: Vec<(String, String)>,
}
impl Screen {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            rows: vec![],
        }
    }
    pub fn field(mut self, label: impl Into<String>, value: impl ToString) -> Self {
        self.rows.push((label.into(), value.to_string()));
        self
    }
}
pub struct App {
    pub name: &'static str,
    pub flag: &'static str,
    pub actions: &'static [&'static str],
    pub render: fn(&dyn Data, usize) -> Result<Screen>,
}
impl App {
    pub fn load(&self, source: &dyn Data, index: usize) -> Result<Screen> {
        if index >= self.actions.len() {
            return Err("Unknown action".into());
        }
        (self.render)(source, index)
    }
}
#[path = "../apps/drive_inspector.rs"]
mod drive_inspector;
pub static APPS: &[App] = &[drive_inspector::APP];

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake;
    impl Data for Fake {
        fn volume(&self, path: &str) -> Result<Disk> {
            assert_eq!(path, "/sd");
            Ok(Disk {
                mounted: true,
                capacity: 1000,
                free: 125,
                ..Disk::default()
            })
        }
        fn entries(&self, _: &str) -> Result<Vec<Row>> {
            Ok(vec![])
        }
        fn system(&self) -> Result<Resources> {
            unreachable!()
        }
        fn text(&self, _: &str) -> Result<String> {
            unreachable!()
        }
    }
    #[test]
    fn fixture_renders_drive_app_without_hardware() {
        let app = &APPS[0];
        let s = app.load(&Fake, 1).unwrap();
        assert!(s.rows.iter().any(|(_, v)| v == "875 bytes"));
        assert!(app.load(&Fake, 10).is_err());
    }
}

/// A launcher snapshot. IDs are opaque to applications, and no credential is passed.
#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub app: String,
    pub origin: String,
    pub mac: String,
    pub ip: Option<String>,
    pub status: String,
    pub online: bool,
    pub service: &'static str,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Capability {
    Files,
    Telemetry,
    Timer,
}
impl Device {
    pub fn supports(&self, c: Capability) -> bool {
        match c {
            Capability::Files | Capability::Timer => self.service == "thumbos",
            Capability::Telemetry => matches!(
                self.service,
                "thumbos"
                    | "homemail"
                    | "party"
                    | "mastomini"
                    | "mastomini-bots"
                    | "housemetrics"
                    | "remotestorage"
            ),
        }
    }
    pub fn label(&self) -> &str {
        if self.service == "thumbos" {
            "Chonkster"
        } else {
            self.origin.trim_start_matches("https://")
        }
    }
}
