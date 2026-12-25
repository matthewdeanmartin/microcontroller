//! Household application registry and Windows launcher.
use super::*;
use admin::*;
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, process::Child};
#[path = "manager/discovery.rs"]
mod discovery;
#[path = "manager/fusuma.rs"]
pub(crate) mod fusuma;
#[path = "manager/windows.rs"]
mod windows;
use discovery::{Entry, State};
pub(crate) use windows::gui_command;
pub(super) use windows::{bridge, home, instance, lock, options, remember_position, save};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
enum Kind {
    Files,
    Docs,
    Metrics,
    Sre,
    Town,
    Bots,
    Mail,
    Party,
    Published,
}
impl Kind {
    fn network(name: &str) -> Option<Self> {
        match name {
            "housemetrics" => Some(Self::Metrics),
            "remotestorage" => Some(Self::Docs),
            "mastomini" => Some(Self::Town),
            "party" => Some(Self::Party),
            "homemail" => Some(Self::Mail),
            "mastomini-bots" => Some(Self::Sre),
            _ => None,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Files => "File Manager",
            Self::Docs => "Documents",
            Self::Metrics => "HouseMetrics",
            Self::Sre => "SRE Monitor",
            Self::Town => "TownSquare",
            Self::Bots => "Bot Manager",
            Self::Mail => "Post Office",
            Self::Party => "Party",
            Self::Published => "Board-served Shoji",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Files => "disk",
            Self::Docs => "folder",
            Self::Metrics => "chart",
            Self::Sre => "fleet",
            Self::Town => "folder",
            Self::Bots => "fleet",
            Self::Mail => "folder",
            Self::Party => "calendar",
            Self::Published => "folder",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Files => "Chonkster   •   Internal flash and SD card",
            Self::Docs => "remoteStorage   •   Personal documents",
            Self::Metrics => "Environmental readings and trends",
            Self::Sre => "Mastomini Bots   •   Fleet and incidents",
            Self::Town => "Mastomini   •   Neighborhood timeline",
            Self::Bots => "Mastomini Bots   •   Accounts and schedules",
            Self::Mail => "Home Mail   •   Household mailboxes",
            Self::Party => "Party   •   Clubs, events and RSVPs",
            Self::Published => "Shoji interface published by this device",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Profile {
    kind: Kind,
    origin: String,
    mac: String,
    ip: Option<IpAddr>,
    reopen: bool,
    #[serde(default)]
    published: String,
}
impl Profile {
    fn title(&self) -> &str {
        if self.kind == Kind::Published && !self.published.is_empty() {
            &self.published
        } else {
            self.kind.title()
        }
    }
    fn key(&self) -> String {
        use sha2::{Digest, Sha256};
        format!(
            "{:x}",
            Sha256::digest(format!(
                "{}{}|{}",
                match self.kind {
                    Kind::Bots => "bots|",
                    Kind::Published => "served|",
                    _ => "",
                },
                self.origin,
                self.mac
            ))
        )[..16]
            .into()
    }
}
#[derive(Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    schema: u8,
    profiles: Vec<Profile>,
    #[serde(default)]
    apps: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: 4,
            apps: vec![],
            profiles: [
                (Kind::Files, "USB · Chonkster", "80:f1:b2:d7:26:0e"),
                (
                    Kind::Docs,
                    "https://remotestorage.local",
                    "a4:cb:8f:d3:60:38",
                ),
                (
                    Kind::Metrics,
                    "https://housemetrics.local",
                    "80:65:99:f0:1c:9c",
                ),
                (
                    Kind::Sre,
                    "https://mastomini-bots.local",
                    "ac:a7:04:2c:38:b8",
                ),
                (Kind::Town, "https://mastomini.local", ""),
                (
                    Kind::Bots,
                    "https://mastomini-bots.local",
                    "ac:a7:04:2c:38:b8",
                ),
                (Kind::Mail, "https://homemail.local", ""),
                (
                    Kind::Published,
                    "https://gamematcher.local",
                    "ac:eb:e6:1e:13:40",
                ),
                (Kind::Published, "https://ops.local", "80:65:99:f0:7b:68"),
                (
                    Kind::Published,
                    "https://ops-api.local",
                    "a4:cb:8f:d5:21:88",
                ),
                (
                    Kind::Published,
                    "https://meritledger.local",
                    "28:84:85:b1:70:e4",
                ),
                (Kind::Party, "https://party.local", "ac:a7:04:2c:29:9c"),
            ]
            .into_iter()
            .map(|(kind, origin, mac)| Profile {
                kind,
                origin: origin.into(),
                mac: mac.into(),
                ip: None,
                reopen: false,
                published: String::new(),
            })
            .collect(),
        }
    }
}
pub(super) fn resolve(base: &str) -> Option<String> {
    if base.starts_with("https://") && base.ends_with(".local") {
        discovery::discover().remove(base)
    } else {
        None
    }
}
const SETTINGS: &str = "household.json";
fn valid_origin(base: &str) -> bool {
    reqwest::Url::parse(base)
        .is_ok_and(|u| u.scheme() == "https" && u.origin().ascii_serialization() == base)
}
impl Settings {
    fn load() -> std::io::Result<Self> {
        let data = match std::fs::read(windows::home().join(SETTINGS)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let mut s: Self = serde_json::from_slice(&data)?;
        s.migrate();
        if s.profiles.len() > 64
            || s.profiles
                .iter()
                .any(|p| p.kind != Kind::Files && !valid_origin(&p.origin))
        {
            return Err(std::io::Error::other("Invalid household profile"));
        }
        Ok(s)
    }
    fn migrate(&mut self) {
        let s = self;
        if s.schema == 0 {
            for mut p in Self::default()
                .profiles
                .into_iter()
                .filter(|p| matches!(p.kind, Kind::Bots | Kind::Town | Kind::Mail))
            {
                if p.kind == Kind::Bots
                    && let Some(existing) = s.profiles.iter().find(|v| v.kind == Kind::Sre)
                {
                    p.origin.clone_from(&existing.origin);
                    p.mac.clone_from(&existing.mac);
                    p.ip = existing.ip;
                }
                if s.profiles.len() < 64 && !s.profiles.iter().any(|old| old.kind == p.kind) {
                    s.profiles.push(p);
                }
            }
            s.schema = 1;
        }
        if s.schema == 1 {
            if s.profiles.len() < 64 && !s.profiles.iter().any(|p| p.kind == Kind::Party) {
                s.profiles.push(
                    Self::default()
                        .profiles
                        .into_iter()
                        .find(|p| p.kind == Kind::Party)
                        .unwrap(),
                );
            }
            s.schema = 2;
        }
        if matches!(s.schema, 2 | 3) {
            for p in Self::default()
                .profiles
                .into_iter()
                .filter(|p| p.kind == Kind::Published)
            {
                // A schema-3 user may have explicitly forgotten the earlier hosts.
                if s.schema == 3
                    && !matches!(
                        p.origin.as_str(),
                        "https://ops-api.local" | "https://meritledger.local"
                    )
                {
                    continue;
                }
                if s.profiles.len() < 64 && !s.profiles.iter().any(|old| old.origin == p.origin) {
                    s.profiles.push(p);
                }
            }
            s.schema = 4;
        }
    }
}
#[test]
fn published_migration_and_companion_windows_have_distinct_keys() {
    let mut settings = Settings {
        schema: 2,
        ..Settings::default()
    };
    settings.profiles.retain(|p| p.kind != Kind::Published);
    settings.migrate();
    settings.migrate();
    let mut keys = std::collections::HashSet::new();
    assert_eq!(
        settings
            .profiles
            .iter()
            .filter(|p| p.kind == Kind::Published)
            .count(),
        4
    );
    for profile in &settings.profiles {
        assert!(keys.insert(profile.key()));
        if matches!(profile.kind, Kind::Metrics | Kind::Docs) {
            let companion = Profile {
                kind: Kind::Published,
                ..profile.clone()
            };
            assert!(keys.insert(companion.key()));
        }
    }
    settings.profiles.retain(|p| p.kind != Kind::Published);
    settings.migrate();
    assert!(!settings.profiles.iter().any(|p| p.kind == Kind::Published));
}
#[test]
fn party_migration_preserves_saved_connections_and_forget() {
    let mut s = Settings::default();
    s.profiles.retain(|p| p.kind != Kind::Party);
    s.schema = 1;
    s.profiles[0].reopen = true;
    s.migrate();
    s.migrate();
    assert!(s.profiles[0].reopen);
    assert_eq!(
        s.profiles.iter().filter(|p| p.kind == Kind::Party).count(),
        1
    );
    s.profiles.retain(|p| p.kind != Kind::Party);
    s.migrate();
    assert!(!s.profiles.iter().any(|p| p.kind == Kind::Party));
}
struct Manager {
    settings: Settings,
    entries: Vec<Entry>,
    selected: usize,
    rx: Option<Receiver<Entry>>,
    status: String,
    add: bool,
    origin: String,
    kind: Kind,
    children: Vec<(String, Child)>,
    player: player::Launcher,
    restore: bool,
    readonly: bool,
    desk: Option<fusuma::Bus>,
}
impl Manager {
    fn new(ctx: &Context) -> Self {
        Self::with_restore(ctx, true)
    }
    fn with_restore(ctx: &Context, restore: bool) -> Self {
        let loaded = Settings::load();
        let readonly = loaded.is_err();
        let mut manager = Self {
            settings: loaded.unwrap_or_default(),
            entries: vec![],
            selected: 0,
            rx: None,
            status: String::new(),
            add: false,
            origin: "https://".into(),
            kind: Kind::Sre,
            children: vec![],
            player: Default::default(),
            restore: restore && std::env::var_os("EFRAME_SCREENSHOT_TO").is_none(),
            readonly: readonly || !restore,
            desk: fusuma::bus(ctx),
        };
        if manager.restore {
            manager.restore_apps();
        }
        manager.refresh(ctx);
        manager
    }
    fn save(&mut self) {
        if !self.readonly
            && let Err(err) = windows::save(SETTINGS, &self.settings)
        {
            self.status = format!("Save failed. {err}");
        }
    }
    fn refresh(&mut self, ctx: &Context) {
        self.entries = self
            .settings
            .profiles
            .iter()
            .cloned()
            .map(Entry::new)
            .collect();
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        if fusuma::preview() {
            self.restore = false;
            for entry in &mut self.entries {
                entry.state = State::Offline("Offline preview".into());
                entry.profile.mac.clear();
            }
            self.status = "Offline preview    •    Network discovery disabled".into();
            return;
        }
        self.rx = Some(discovery::scan(ctx.clone(), self.settings.profiles.clone()));
        self.status = "Looking for USB and household HTTPS services…".into();
    }
    fn receive(&mut self) {
        self.children
            .retain_mut(|(_, child)| matches!(child.try_wait(), Ok(None)));
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(mut entry) => {
                    let p = &entry.profile;
                    let index = self
                        .entries
                        .iter()
                        .position(|e| e.profile.origin == p.origin && e.profile.kind == p.kind)
                        .unwrap_or(self.entries.len());
                    // A user may change the startup checkbox while HTTPS is in flight.
                    if let Some(saved) = self.settings.profiles.get(index) {
                        entry.profile.reopen = saved.reopen;
                    }
                    let p = &entry.profile;
                    let launch = entry.online() && self.restore && p.reopen;
                    if index < self.settings.profiles.len() && entry.online() {
                        self.settings.profiles[index] = p.clone();
                        self.save();
                    }
                    if index == self.entries.len() {
                        self.entries.push(entry);
                    } else {
                        self.entries[index] = entry;
                    }
                    if launch {
                        self.open(index);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.rx = None;
                    self.restore = false;
                    self.status = format!(
                        "{} available    •    {} saved    •    Double-click an application to open it",
                        self.entries.iter().filter(|e| e.online()).count(),
                        self.settings.profiles.len()
                    );
                }
            }
        }
    }
    fn running(&self, p: &Profile) -> bool {
        let id = p.key();
        if let Some(bus) = &self.desk {
            return bus.running(&id);
        }
        self.children.iter().any(|(key, _)| key == &id) || windows::running(&id)
    }
    fn open(&mut self, index: usize) {
        if self.entries[index].online() {
            self.launch(self.entries[index].profile.clone());
        }
    }
    fn launch(&mut self, profile: Profile) {
        if let Some(bus) = &self.desk {
            bus.profile(profile);
            return;
        }
        if self.running(&profile) {
            return;
        }
        match windows::start(&profile) {
            Ok(child) => {
                self.children.push((profile.key(), child));
                self.status = format!("Opening {}…", profile.title());
            }
            Err(err) => self.status = format!("Launch failed. {err}"),
        }
    }
    fn add_dialog(&mut self, ctx: &Context) {
        let mut add = false;
        Window::new("Add a connection")
            .open(&mut self.add)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Application");
                ui.set_max_width(440.);
                ui.horizontal_wrapped(|ui| {
                    for kind in [
                        Kind::Docs,
                        Kind::Metrics,
                        Kind::Sre,
                        Kind::Town,
                        Kind::Bots,
                        Kind::Mail,
                        Kind::Party,
                        Kind::Published,
                    ] {
                        ui.selectable_value(&mut self.kind, kind, kind.title());
                    }
                });
                ui.label("HTTPS origin");
                ui.add(TextEdit::singleline(&mut self.origin).desired_width(390.));
                let base = self.origin.trim().trim_end_matches('/');
                let valid = valid_origin(base)
                    && !self
                        .entries
                        .iter()
                        .any(|e| e.profile.origin == base && e.profile.kind == self.kind);
                ui.small("Use a unique HTTPS address without a path or credentials.");
                add = button(ui, "Save and verify", valid).clicked();
            });
        if add {
            self.settings.profiles.push(Profile {
                kind: self.kind,
                origin: self.origin.trim().trim_end_matches('/').into(),
                ip: None,
                mac: String::new(),
                reopen: false,
                published: String::new(),
            });
            self.add = false;
            self.selected = self.settings.profiles.len() - 1;
            self.origin = "https://".into();
            self.save();
            self.refresh(ctx);
        }
    }
    fn catalog() -> impl Iterator<Item = (&'static str, &'static str)> {
        utilities::tools().chain([
            ("Transfers", "--transfers"),
            ("Trusted Devices", "--devices"),
        ])
    }
    fn app_key(arg: &str) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(format!("accessory|{arg}")))[..16].into()
    }
    fn app_open(&self, arg: &str) -> bool {
        let key = Self::app_key(arg);
        if let Some(bus) = &self.desk {
            return bus.running(&key);
        }
        self.children.iter().any(|(id, _)| *id == key) || windows::running(&key)
    }
    fn open_app(&mut self, arg: &str) {
        let Some((title, flag)) = Self::catalog().find(|(_, flag)| *flag == arg) else {
            return;
        };
        if let Some(bus) = &self.desk {
            bus.open(flag);
            return;
        }
        if self.app_open(arg) {
            self.status = format!("{title} is already open.");
            return;
        }
        let key = Self::app_key(flag);
        match windows::window_command(&key).and_then(|mut cmd| cmd.arg(flag).spawn()) {
            Ok(child) => {
                self.children.push((key, child));
                self.status = format!("Opened {title}");
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn restore_apps(&mut self) {
        for (_, flag) in Self::catalog() {
            if self.settings.apps.iter().any(|a| a == flag) {
                self.open_app(flag);
            }
        }
    }
    fn content(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button(RichText::new("Accessories…").strong().color(NAVY), |ui| {
                ui.set_min_width(222.);
                ScrollArea::vertical().max_height(330.).show(ui, |ui| {
                    for (name, flag) in Self::catalog() {
                        let open = self.app_open(flag);
                        let label = if open {
                            format!("{name}  ·  Open")
                        } else {
                            name.into()
                        };
                        if ui
                            .add_enabled(!open || self.desk.is_some(), Button::new(label))
                            .clicked()
                        {
                            self.open_app(flag);
                            ui.close();
                        }
                    }
                });
            });
            for (name, arg) in [
                ("Transfers…", "--transfers"),
                ("Trusted Devices…", "--devices"),
            ] {
                if button(ui, name, true).clicked() {
                    self.open_app(arg)
                }
            }
            if button(ui, "Discover", self.rx.is_none()).clicked() {
                self.refresh(ui.ctx());
            }
            if button(
                ui,
                "Add connection…",
                !self.readonly && self.settings.profiles.len() < 64,
            )
            .clicked()
            {
                self.add = true;
            }
            if button(ui, "Save desktop", !self.readonly)
                .on_hover_text("Reopen the currently running windows next time")
                .clicked()
            {
                for i in 0..self.settings.profiles.len() {
                    self.settings.profiles[i].reopen = self.running(&self.settings.profiles[i]);
                }
                self.settings.apps = Self::catalog()
                    .filter(|(_, arg)| self.app_open(arg))
                    .map(|(_, arg)| arg.into())
                    .collect();
                if let Some(bus) = &self.desk {
                    bus.save();
                }
                self.status = "Saved the open applications for next time.".into();
                self.save();
            }
            if button(ui, "Restore desktop", self.rx.is_none()).clicked() {
                if let Some(bus) = &self.desk {
                    bus.restore();
                }
                self.restore_apps();
                self.restore = true;
                self.refresh(ui.ctx());
            }
        });
        ui.separator();
        let mut open = None;
        let mut board_ui = None;
        ui.columns(2, |cols| {
            section(&mut cols[0], "Household applications");
            paper(&mut cols[0], |ui| {
                for (i, e) in self.entries.iter().enumerate() {
                    let p = &e.profile;
                    let (detail, c) = match &e.state {
                        State::Checking => ("Checking…", BLACK),
                        State::Changed(_) => ("Identity changed", RED),
                        State::Offline(_) => ("Offline", RED),
                        State::Online(_) if self.running(p) => ("Window open", NAVY),
                        State::Online(_) => ("Available", GREEN),
                    };
                    let r = row(
                        ui,
                        p.title(),
                        &format!(
                            "{}    {}",
                            detail,
                            if p.kind == Kind::Files {
                                "Chonkster · USB or Wi-Fi"
                            } else {
                                p.origin.trim_start_matches("https://")
                            }
                        ),
                        i == self.selected,
                        c,
                        Some(p.kind.icon()),
                    );
                    if r.clicked() {
                        self.selected = i;
                    }
                    if r.double_clicked() {
                        open = Some(i);
                    }
                }
            });
            let ui = &mut cols[1];
            section(ui, "Connection");
            let i = self.selected;
            let Some(e) = self.entries.get(i).cloned() else {
                return;
            };
            let p = &e.profile;
            let saved = i < self.settings.profiles.len();
            let running = self.running(p);
            ui.add_space(5.);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26., 23.), Sense::hover());
                icon(ui, r.min, p.kind.icon());
                ui.heading(p.title());
            });
            ui.label(p.kind.description());
            ui.separator();
            ui.add_space(7.);
            field(
                ui,
                "Endpoint",
                if p.kind == Kind::Files {
                    "Chonkster · USB or Wi-Fi"
                } else {
                    &p.origin
                },
            );
            if !p.mac.is_empty() {
                field(ui, "Board MAC", &p.mac);
            }
            match &e.state {
                State::Checking => {
                    ui.label("Looking for device…");
                }
                State::Online(address) => {
                    field(
                        ui,
                        if p.kind == Kind::Files {
                            "Connection"
                        } else {
                            "IP address"
                        },
                        address,
                    );
                }
                State::Offline(err) | State::Changed(err) => {
                    ui.colored_label(RED, err);
                }
            }
            ui.add_space(10.);
            if saved {
                if ui
                    .add_enabled(
                        !self.readonly,
                        Checkbox::new(
                            &mut self.settings.profiles[i].reopen,
                            "Open when Program Manager starts",
                        ),
                    )
                    .changed()
                {
                    self.save();
                }
            } else if button(
                ui,
                "Remember connection",
                !self.readonly && self.settings.profiles.len() < 64,
            )
            .clicked()
            {
                self.settings.profiles.push(p.clone());
                self.save();
                self.refresh(ui.ctx());
                return;
            }
            ui.horizontal(|ui| {
                if button(
                    ui,
                    if running {
                        "Window open"
                    } else {
                        "Open window"
                    },
                    e.online() && (!running || self.desk.is_some()),
                )
                .clicked()
                {
                    open = Some(i);
                }
                if p.kind == Kind::Files && button(ui, "Board UI (Wi-Fi)", e.online()).clicked() {
                    board_ui = Some(Profile {
                        kind: Kind::Published,
                        origin: thumbos::player::BASE.into(),
                        published: "Chonkster".into(),
                        ip: None,
                        ..p.clone()
                    });
                }
                if matches!(p.kind, Kind::Docs | Kind::Metrics)
                    && !p.published.is_empty()
                    && button(ui, "Board UI", e.online()).clicked()
                {
                    board_ui = Some(Profile {
                        kind: Kind::Published,
                        ..p.clone()
                    });
                }
                if p.kind == Kind::Files
                    && button(ui, "Media Player…", !self.player.busy()).clicked()
                {
                    self.player.request(None);
                    ui.ctx().request_repaint();
                }
                if p.kind != Kind::Files && e.online() {
                    ui.hyperlink_to(
                        "Website",
                        if p.kind == Kind::Sre {
                            format!("{}/app/sre", p.origin)
                        } else {
                            p.origin.clone()
                        },
                    );
                }
            });
            if saved
                && p.kind != Kind::Files
                && button(ui, "Forget connection", !self.readonly && !running).clicked()
            {
                self.settings.profiles.remove(i);
                self.save();
                self.refresh(ui.ctx());
                open = None;
            }
        });
        if let Some(p) = board_ui {
            self.launch(p);
        }
        if let Some(i) = open.filter(|&i| i < self.entries.len()) {
            self.open(i);
        }
    }
}
// Standalone Network Neighborhood has no Fusuma bus to borrow. Reuse the
// verified discovery and launch path without restoring or saving a second desktop.
pub(crate) struct Directory(Manager);
impl Directory {
    pub fn new(ctx: &Context) -> Self {
        Self(Manager::with_restore(ctx, false))
    }
    pub fn entries(&mut self) -> Vec<thumbos::sdk::Device> {
        self.0.receive();
        fusuma::describe(self.0.entries.clone())
    }
    pub fn discover(&mut self, ctx: &Context) {
        if self.0.rx.is_none() {
            self.0.refresh(ctx);
        }
    }
    pub fn open(&mut self, id: &str) {
        if let Some(i) = self.0.entries.iter().position(|e| e.profile.key() == id) {
            self.0.open(i);
        }
    }
}
impl eframe::App for Manager {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.receive();
        if self.desk.as_ref().is_some_and(|b| b.take_refresh()) && self.rx.is_none() {
            self.refresh(ctx);
        }
        if let Some(bus) = &self.desk {
            bus.publish(&self.entries, self.rx.is_some());
        }
        self.player.poll(ctx, &mut self.status);
        let status = if self.readonly {
            "Saved settings could not be read. Using defaults without overwriting them.".into()
        } else {
            self.status.clone()
        };
        console(ctx, "Program Manager    •    thumbOS", &status, |ui| {
            self.content(ui)
        });
        if self.add {
            self.add_dialog(ctx);
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}
pub(super) fn launch() -> eframe::Result {
    eframe::run_native(
        "Program Manager  —  Shoji",
        options([940., 575.], [800., 540.]),
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            let mut app = Manager::new(&cc.egui_ctx);
            if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
                let end = Instant::now() + Duration::from_secs(30);
                while app.rx.is_some() && Instant::now() < end {
                    app.receive();
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
#[test]
fn old_desktop_and_catalog_are_compatible() {
    let s: Settings = serde_json::from_str(r#"{"profiles":[]}"#).unwrap();
    assert!(s.apps.is_empty());
    let mut ids = std::collections::HashSet::new();
    for (_, flag) in Manager::catalog() {
        assert!(flag.starts_with("--"));
        assert!(ids.insert(Manager::app_key(flag)));
    }
    assert!(ids.len() >= 9);
}
