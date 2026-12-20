//! A desktop inside one native viewport. Only the transport bridge is a helper process.
//! Each application has its own egui memory and a private local coordinate system.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};
#[path = "fusuma/chrome.rs"]
mod chrome;
#[path = "fusuma/surface.rs"]
mod surface;
#[cfg(test)]
#[path = "fusuma/tests.rs"]
mod tests;
use chrome::Skin;
use surface::Surface;
pub(crate) fn preview() -> bool {
    cfg!(test)
        || (std::env::var_os("EFRAME_SCREENSHOT_TO").is_some()
            && std::env::var_os("SHOJI_PREVIEW").is_some())
}
const MANAGER: &str = "--manager";
const LAYOUT: &str = "fusuma.json";
const CAP: f32 = 29.;
const EDGE: f32 = 4.;
const BAR: f32 = 39.;

#[derive(Default)]
struct Mail {
    open: HashSet<String>,
    requests: Vec<Action>,
    entries: Vec<Entry>,
    scanning: bool,
    refresh: bool,
}
#[derive(Clone, Default)]
pub(super) struct Bus(Arc<Mutex<Mail>>);
#[derive(Clone)]
enum Action {
    Open(String),
    Profile(Profile),
    Style(Era),
    Save,
    Restore,
    Focus(String),
    Minimize(String),
    Zoom(String),
    Close(String),
    Tile,
    Cascade,
    Menu,
    Styles,
    Fullscreen,
    ShowDesktop,
}
impl Bus {
    fn send(&self, a: Action) {
        self.0.lock().unwrap().requests.push(a);
    }
    pub(super) fn open(&self, id: &str) {
        self.send(Action::Open(id.into()));
    }
    pub(super) fn profile(&self, p: Profile) {
        self.send(Action::Profile(p));
    }
    pub(super) fn save(&self) {
        self.send(Action::Save);
    }
    pub(super) fn restore(&self) {
        self.send(Action::Restore);
    }
    pub(super) fn running(&self, id: &str) -> bool {
        self.0.lock().unwrap().open.contains(id)
    }
    pub(super) fn take_refresh(&self) -> bool {
        std::mem::take(&mut self.0.lock().unwrap().refresh)
    }
    pub(super) fn publish(&self, entries: &[Entry], scanning: bool) {
        let mut m = self.0.lock().unwrap();
        m.entries.clear();
        m.entries.extend_from_slice(entries);
        m.scanning = scanning;
    }
}
#[derive(Clone)]
struct Link {
    bus: Bus,
    profile: Option<Profile>,
    era: Era,
}
fn link(ctx: &Context) -> Option<Link> {
    ctx.data(|d| d.get_temp(Id::new("fusuma")))
}
pub(super) fn bus(ctx: &Context) -> Option<Bus> {
    link(ctx).map(|s| s.bus)
}
pub(crate) fn era(ctx: &Context) -> Option<Era> {
    link(ctx).map(|s| s.era)
}
pub(crate) fn embedded(ctx: &Context) -> bool {
    era(ctx).is_some()
}
pub(crate) fn origin(ctx: &Context) -> Option<String> {
    link(ctx)?.profile.map(|p| p.origin)
}
pub(crate) fn ip(ctx: &Context) -> Option<String> {
    link(ctx)?.profile?.ip.map(|ip| ip.to_string())
}
pub(crate) fn devices(ctx: &Context) -> Vec<thumbos::sdk::Device> {
    let entries = if let Some(bus) = bus(ctx) {
        bus.0.lock().unwrap().entries.clone()
    } else {
        Settings::load()
            .unwrap_or_default()
            .profiles
            .into_iter()
            .map(Entry::new)
            .collect()
    };
    describe(entries)
}
pub(super) fn describe(entries: Vec<Entry>) -> Vec<thumbos::sdk::Device> {
    entries
        .into_iter()
        .map(|e| {
            let p = &e.profile;
            let service = match p.kind {
                Kind::Files => "thumbos",
                Kind::Town => "mastomini",
                Kind::Bots | Kind::Sre => "mastomini-bots",
                Kind::Published => "published",
                Kind::Party => "party",
                Kind::Mail => "homemail",
                Kind::Docs => "remotestorage",
                Kind::Metrics => "housemetrics",
            };
            let status = match &e.state {
                State::Online(s) => format!("Online  ·  {s}"),
                State::Offline(s) => format!("Offline  ·  {s}"),
                State::Checking => "Checking".into(),
                State::Changed(s) => s.clone(),
            };
            thumbos::sdk::Device {
                id: p.key(),
                app: p.title().into(),
                origin: p.origin.clone(),
                mac: p.mac.clone(),
                ip: p.ip.map(|i| i.to_string()),
                online: e.online(),
                status,
                service,
            }
        })
        .collect()
}
pub(crate) fn discover(ctx: &Context) {
    if let Some(bus) = bus(ctx) {
        bus.0.lock().unwrap().refresh = true;
    }
}
pub(crate) fn open_device(ctx: &Context, id: &str) -> bool {
    let Some(bus) = bus(ctx) else { return false };
    let entry = bus
        .0
        .lock()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.online() && e.profile.key() == id)
        .cloned();
    if let Some(e) = entry {
        bus.profile(e.profile);
        return true;
    }
    false
}
pub(crate) fn shortcut(ctx: &Context, flag: &str) -> bool {
    if let Some(bus) = bus(ctx) {
        bus.open(flag);
        true
    } else {
        false
    }
}
pub(crate) fn change_era(ctx: &Context, era: Era) -> bool {
    if let Some(bus) = bus(ctx) {
        bus.send(Action::Style(era));
        true
    } else {
        false
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Placement {
    id: String,
    pos: [f32; 2],
    size: [f32; 2],
    minimized: bool,
    zoom: bool,
}
impl Placement {
    fn rect(&self, work: Rect) -> Rect {
        let size = Vec2::from(self.size).max(vec2(300., 190.)).min(work.size());
        let at = Pos2::from(self.pos).max(work.min).min(work.max - size);
        Rect::from_min_size(at, size)
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LayoutState {
    panes: Vec<Placement>,
    tiled: bool,
    active: Option<String>,
}
fn layout() -> LayoutState {
    let mut state = std::fs::read(windows::home().join(LAYOUT))
        .ok()
        .and_then(|d| serde_json::from_slice::<LayoutState>(&d).ok())
        .unwrap_or_default();
    state.panes.truncate(90);
    state
        .panes
        .retain(|p| p.pos.iter().chain(&p.size).all(|n| n.is_finite()));
    state
}
struct Pane {
    place: Placement,
    title: String,
    flag: String,
    rect: Rect,
    surface: Surface,
    closing: bool,
}
impl Pane {
    fn id(&self) -> &str {
        &self.place.id
    }
    fn body(&self) -> Rect {
        let r = self.rect.shrink(EDGE);
        r.with_min_y(r.top() + CAP)
    }
    fn cap(&self) -> Rect {
        let r = self.rect.shrink(EDGE);
        r.with_max_y(r.top() + CAP)
    }
}
#[derive(PartialEq, Clone, Copy)]
enum Menu {
    Start,
    Styles,
}
struct Drag {
    id: String,
    at: Pos2,
    rect: Rect,
    resize: bool,
}
struct Desk {
    bus: Bus,
    windows: Vec<Pane>,
    era: Era,
    work: Rect,
    menu: Option<Menu>,
    selection: Option<usize>,
    tasks: Vec<String>,
    drag: Option<Drag>,
    capture: Option<String>,
    chrome_press: bool,
    layout: LayoutState,
    pending: Vec<String>,
    toast: Option<(String, Instant)>,
    tiled: bool,
    active: Option<String>,
    restoring: bool,
    initialized: bool,
}
impl Desk {
    fn new() -> Self {
        let layout = layout();
        Self {
            bus: Bus::default(),
            windows: vec![],
            era: Era::load(),
            work: Rect::NOTHING,
            menu: None,
            selection: None,
            tasks: vec![],
            drag: None,
            capture: None,
            chrome_press: false,
            tiled: layout.tiled,
            layout,
            pending: vec![],
            toast: None,

            active: None,
            restoring: true,
            initialized: false,
        }
    }
    fn tell(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn index(&self, key: &str) -> Option<usize> {
        self.windows.iter().position(|p| p.id() == key)
    }
    fn focus(&mut self, id: &str) {
        if let Some(i) = self.index(id) {
            self.windows[i].place.minimized = false;
            if !self.tiles() {
                let p = self.windows.remove(i);
                self.windows.push(p);
            }
            self.active = Some(id.into());
        }
    }
    fn tiles(&self) -> bool {
        self.tiled || self.era == Era::W1
    }
    fn fallback(&mut self) {
        self.active = self
            .windows
            .iter()
            .rev()
            .find(|p| !p.place.minimized)
            .map(|p| p.id().to_owned());
    }
    fn open(&mut self, ctx: &Context, flag: &str, profile: Option<Profile>) {
        let (id, name) = if let Some(p) = &profile {
            (p.key(), p.kind.title())
        } else if flag == MANAGER {
            (MANAGER.into(), "Program Manager")
        } else if let Some((name, _)) = Manager::catalog().find(|(_, f)| *f == flag) {
            (Manager::app_key(flag), name)
        } else {
            let kind = match flag {
                "--chonkster" => Kind::Files,
                "--storage" => Kind::Docs,
                "--metrics" => Kind::Metrics,
                "--sre" => Kind::Sre,
                "--town" => Kind::Town,
                "--bots" => Kind::Bots,
                "--party" => Kind::Party,
                "--mail" => Kind::Mail,
                _ => return,
            };
            let (item, scanning) = {
                let m = self.bus.0.lock().unwrap();
                (
                    m.entries
                        .iter()
                        .find(|e| e.profile.kind == kind && e.online())
                        .cloned(),
                    m.scanning,
                )
            };
            if let Some(e) = item {
                self.open(ctx, flag, Some(e.profile));
            } else if scanning {
                if !self.pending.iter().any(|s| s == flag) {
                    self.pending.push(flag.into());
                }
                self.tell(format!("Looking for {}…", kind.title()));
            } else {
                self.focus(MANAGER);
                self.tell(format!(
                    "{} unavailable. Check the connection in Program Manager.",
                    kind.title()
                ));
            }
            return;
        };
        if self.index(&id).is_some() {
            if !self.restoring || !self.layout.panes.iter().any(|p| p.id == id && p.minimized) {
                self.focus(&id);
            }
            return;
        }
        let (preferred, min) = dimensions(flag);
        let body_size = preferred
            .min(self.work.size() - vec2(12., 42.))
            .max(vec2(320., 200.));
        let size = body_size + vec2(2. * EDGE, 2. * EDGE + CAP);
        let n = self.windows.len();
        let offset = vec2(34., 32.) * ((n % 6) as f32);
        let pos = self.work.center() - size * 0.5 + vec2(32., -18.) + offset;
        let mut place = Placement {
            id: id.clone(),
            size: size.into(),
            pos: pos.into(),
            minimized: false,
            zoom: false,
        };
        if let Some(saved) = self.layout.panes.iter().find(|p| p.id == id) {
            place = saved.clone();
            if !self.restoring {
                place.minimized = false;
            }
        }
        let rect = place.rect(self.work);
        let title = profile.as_ref().map_or(name, Profile::title).to_owned();
        let surface = Surface::new(
            ctx,
            Link {
                bus: self.bus.clone(),
                profile,
                era: self.era,
            },
            flag,
            min,
        );
        self.bus.0.lock().unwrap().open.insert(id.clone());
        if !place.minimized {
            self.active = Some(id);
        }
        self.tasks.push(place.id.clone());
        self.windows.push(Pane {
            title,
            flag: flag.into(),
            surface,
            place,
            rect,
            closing: false,
        });
        ctx.request_repaint();
    }
    fn save(&mut self) {
        self.layout = LayoutState {
            panes: self.windows.iter().map(|p| p.place.clone()).collect(),
            active: self.active.clone(),
            tiled: self.tiled,
        };
        match windows::save(LAYOUT, &self.layout) {
            Ok(()) => self.tell("Desktop saved"),
            Err(e) => self.tell(format!("Could not save layout. {e}")),
        }
    }
    fn arrange(&mut self) {
        let tile = self.tiles();
        let visible = self
            .windows
            .iter()
            .filter(|p| !p.place.minimized)
            .count()
            .max(1);
        let cols = (visible as f32).sqrt().ceil() as usize;
        let rows = visible.div_ceil(cols);
        let work = self.work;
        let zoom = tile
            && self
                .windows
                .iter()
                .any(|p| self.active.as_deref() == Some(p.id()) && p.place.zoom);
        for (i, p) in self
            .windows
            .iter_mut()
            .filter(|p| !p.place.minimized)
            .enumerate()
        {
            p.rect = if p.place.zoom && (!tile || zoom && self.active.as_deref() == Some(p.id())) {
                work
            } else if tile {
                let row = i / cols;
                let count = cols.min(visible - row * cols);
                let cell = work.size() / vec2(count as f32, rows as f32);
                Rect::from_min_size(work.min + cell * vec2((i % cols) as f32, row as f32), cell)
                    .shrink(1.)
            } else {
                p.place.rect(work)
            };
        }
    }
    fn order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.place.minimized)
            .map(|(i, _)| i)
            .collect();
        if self.tiles() {
            ids.sort_by_key(|i| Some(self.windows[*i].id()) == self.active.as_deref());
        }
        ids
    }
    fn apply(&mut self, ctx: &Context, a: Action) {
        self.menu = None;
        self.selection = None;
        match a {
            Action::Open(flag) => self.open(ctx, &flag, None),
            Action::Profile(p) => {
                let f = match p.kind {
                    Kind::Files => "--chonkster",
                    Kind::Docs => "--storage",
                    Kind::Metrics => "--metrics",
                    Kind::Sre => "--sre",
                    Kind::Town => "--town",
                    Kind::Bots => "--bots",
                    Kind::Published => "--served",
                    Kind::Party => "--party",
                    Kind::Mail => "--mail",
                };
                self.open(ctx, f, Some(p))
            }
            Action::Focus(k) => self.focus(&k),
            Action::Minimize(k) => {
                if let Some(i) = self.index(&k) {
                    self.windows[i].place.minimized = true;
                    if self.active.as_ref() == Some(&k) {
                        self.fallback();
                    }
                }
            }
            Action::Zoom(k) => {
                self.focus(&k);
                if let Some(i) = self.index(&k) {
                    self.windows[i].place.zoom ^= true;
                }
            }
            Action::Close(k) => {
                if k == MANAGER {
                    self.apply(ctx, Action::Minimize(k))
                } else if let Some(i) = self.index(&k) {
                    self.windows[i].closing = true;
                }
            }
            Action::Save => self.save(),
            Action::Restore => {
                self.restoring = true;
                self.layout = layout();
                self.tiled = self.layout.tiled;
                for p in &mut self.windows {
                    if let Some(place) = self.layout.panes.iter().find(|s| s.id == p.id()) {
                        p.place = place.clone();
                    }
                }
            }
            Action::Style(era) => {
                self.era = era;
                self.tiled = false;
                for p in &mut self.windows {
                    p.surface.style(era);
                }
                if std::env::var_os("SHOJI_THEME").is_none()
                    && !cfg!(test)
                    && (std::fs::create_dir_all(windows::home())
                        .and_then(|_| std::fs::write(Era::preference(), era.id())))
                    .is_err()
                {
                    self.tell("Style changed for this session only.");
                }
            }
            Action::Tile => {
                self.tiled = true;
                for w in &mut self.windows {
                    w.place.zoom = false;
                }
            }
            Action::Cascade => {
                self.tiled = false;
                for (idx, w) in self.windows.iter_mut().enumerate() {
                    w.place.pos =
                        (self.work.min + vec2(104., 18.) + vec2(33., 31.) * (idx % 7) as f32)
                            .into();
                    w.place.zoom = false;
                    w.place.size = dimensions(&w.flag).0.min(self.work.size() * 0.8).into();
                }
            }
            Action::ShowDesktop => {
                for p in &mut self.windows {
                    p.place.minimized = true;
                }
                self.active = None;
            }
            Action::Menu => self.menu = Some(Menu::Start),
            Action::Styles => self.menu = Some(Menu::Styles),
            Action::Fullscreen => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            )),
        }
        ctx.request_repaint();
    }
}
fn dimensions(flag: &str) -> (Vec2, Vec2) {
    let (w, h, m, n) = match flag {
        MANAGER => (884., 488., 820., 478.),
        "--chonkster" | "--metrics" | "--storage" => (974., 604., 870., 565.),
        "--town" | "--bots" | "--mail" | "--party" | "--served" => (1050., 668., 825., 500.),
        flag if instruments::TOOLS.iter().any(|(_, f)| *f == flag) => (835., 542., 645., 395.),
        "--sre" => (900., 540., 815., 460.),
        "--settings" => (587., 375., 530., 340.),
        "--temperature" => (550., 350., 485., 315.),
        "--devices" => (710., 450., 650., 398.),
        "--transfers" => (810., 435., 705., 375.),
        "--monitor" => (725., 470., 650., 428.),
        "--notepad" => (645., 413., 610., 326.),
        "--shell" => (690., 416., 560., 324.),
        _ => (717., 450., 625., 365.),
    };
    (vec2(w, h), vec2(m, n))
}

pub(crate) fn launch() -> eframe::Result {
    let mut opts = manager::options([1350., 832.], [740., 490.]);
    if std::env::var_os("EFRAME_SCREENSHOT_TO").is_none() {
        opts.viewport = opts.viewport.with_maximized(true);
    }
    eframe::run_native(
        "thumbOS    •    Fusuma",
        opts,
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(Desk::new()))
        }),
    )
}

impl Desk {
    fn keyboard(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut cmd = None;
        input.events.retain(|e| {
            if let Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers: m,
                ..
            } = e
            {
                if self.menu.is_some() {
                    let items = self.popup();
                    let n = items.len();
                    let current = self.selection.unwrap_or(0).min(n - 1);
                    let idx = match key {
                        Key::ArrowUp => (current + n - 1) % n,
                        Key::ArrowDown | Key::Tab => (current + 1) % n,
                        Key::ArrowLeft | Key::ArrowRight if self.menu == Some(Menu::Start) => {
                            let split = chrome::ITEMS.len() + 5;
                            if current < split {
                                (current + split).min(n - 1)
                            } else {
                                (current - split).min(split - 1)
                            }
                        }
                        Key::Enter | Key::Space => {
                            cmd = Some(items[current].action.clone());
                            return false;
                        }
                        _ => current,
                    };
                    self.selection = Some(idx);
                    if matches!(
                        key,
                        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::Tab
                    ) {
                        return false;
                    }
                }
                let hit = match key {
                    Key::F10 => Some(Action::Menu),
                    Key::F9 if self.era.dos() => Some(Action::Styles),
                    Key::F3 if m.ctrl => Some(Action::ShowDesktop),
                    Key::F2 if m.ctrl => self.active.clone().map(Action::Zoom),
                    Key::F1 if m.ctrl => self.active.clone().map(Action::Minimize),
                    Key::F11 => Some(Action::Fullscreen),
                    Key::Escape if self.menu.is_some() => {
                        self.menu = None;
                        return false;
                    }
                    Key::F4 if m.ctrl => self.active.clone().map(Action::Close),
                    Key::Tab if m.ctrl && !self.windows.is_empty() => {
                        let n = self.tasks.len();
                        let i = self
                            .tasks
                            .iter()
                            .position(|k| Some(k) == self.active.as_ref())
                            .unwrap_or(0);
                        let next = if m.shift {
                            (i + n - 1) % n
                        } else {
                            (i + 1) % n
                        };
                        Some(Action::Focus(self.tasks[next].clone()))
                    }
                    Key::F5 if m.ctrl => Some(Action::Tile),
                    Key::F6 if m.ctrl => Some(Action::Cascade),
                    _ if m.ctrl => [
                        Key::Num1,
                        Key::Num2,
                        Key::Num3,
                        Key::Num4,
                        Key::Num5,
                        Key::Num6,
                        Key::Num7,
                    ]
                    .iter()
                    .position(|k| k == key)
                    .map(|i| Action::Style(Era::ALL[i])),
                    _ => None,
                };
                if hit.is_some() {
                    cmd = hit;
                    return false;
                }
            }
            true
        });
        if let Some(a) = cmd {
            if matches!(a, Action::Menu) && self.menu.is_some() {
                self.menu = None;
            } else {
                self.apply(ctx, a);
                if self.menu.is_some() {
                    self.selection = Some(0);
                }
            }
        }
    }
    fn pick(&self, at: Pos2) -> Option<usize> {
        self.order()
            .into_iter()
            .rev()
            .find(|i| self.windows[*i].rect.contains(at))
    }
    fn press(&mut self, ctx: &Context, at: Pos2, double: bool) {
        self.capture = None;
        // A menu action may uncover another app under this same mouse button.
        // Keep the entire click in the shell until the matching release.
        self.chrome_press = true;
        if let Some(item) = self
            .popup()
            .into_iter()
            .chain(self.bar())
            .find(|i| i.rect.contains(at))
        {
            if item.down && matches!(item.action, Action::Menu | Action::Styles) {
                self.menu = None;
            } else {
                self.apply(ctx, item.action);
            }
            return;
        }
        if self.menu.take().is_some() {
            return;
        }
        if let Some(i) = self.pick(at) {
            let pane = &self.windows[i];
            let id = pane.id().to_owned();
            let cap = pane.cap();
            let rect = pane.rect;
            let resize = (at.x >= rect.right() - EDGE
                || at.y >= rect.bottom() - EDGE
                || at.distance(rect.max) < 15.)
                && !pane.place.zoom
                && !self.tiles();
            let title = cap.contains(at);
            if let Some(j) = chrome::controls(cap).iter().position(|b| b.contains(at)) {
                let action = match j {
                    0 => Action::Minimize(id),
                    1 => Action::Zoom(id),
                    _ => Action::Close(id),
                };
                self.apply(ctx, action);
                return;
            }
            if title && double {
                self.apply(ctx, Action::Zoom(id));
                return;
            }
            if resize || (title && !self.tiles() && !pane.place.zoom) {
                self.drag = Some(Drag {
                    id: id.clone(),
                    at,
                    rect,
                    resize,
                });
            } else if pane.body().contains(at) {
                self.chrome_press = false;
                self.capture = Some(id.clone());
            }
            self.focus(&id);
        } else if double {
            for (i, (_, flag)) in chrome::SHORTCUTS.into_iter().enumerate() {
                if chrome::shortcut_rect(self.work, i).contains(at) {
                    self.apply(ctx, Action::Open(flag.into()));
                    return;
                }
            }
        } else {
            self.active = None;
        }
    }
    fn drag_to(&mut self, at: Pos2) {
        if let Some(d) = &self.drag
            && let Some(i) = self.index(&d.id)
        {
            let shift = at - d.at;
            let place = &mut self.windows[i].place;
            if d.resize {
                place.size = (d.rect.size() + shift)
                    .max(vec2(300., 190.))
                    .min(self.work.max - d.rect.min)
                    .into();
            } else {
                place.pos = (d.rect.min + shift)
                    .max(self.work.min)
                    .min(self.work.max - d.rect.size())
                    .into();
            }
        }
    }
    fn dispatch(&mut self, ctx: &Context) {
        let actions = std::mem::take(&mut self.bus.0.lock().unwrap().requests);
        for a in actions {
            self.apply(ctx, a);
        }
        if !self.bus.0.lock().unwrap().scanning {
            for flag in std::mem::take(&mut self.pending) {
                self.open(ctx, &flag, None);
            }
            if self.restoring {
                self.restoring = false;
                self.windows.sort_by_key(|p| {
                    self.layout
                        .panes
                        .iter()
                        .position(|s| s.id == p.id())
                        .unwrap_or(usize::MAX)
                });
                self.fallback();
                if let Some(k) = self.layout.active.clone()
                    && let Some(i) = self.index(&k)
                    && !self.windows[i].place.minimized
                {
                    self.focus(&k);
                }
            }
        }
    }
    fn render(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let screen = ctx.content_rect();
        if screen.width() < 100. || screen.height() < 120. {
            return;
        }
        self.work = screen.with_max_y(screen.bottom() - self.bar_height());
        if !self.initialized {
            self.initialized = true;
            self.open(ctx, MANAGER, None);
        }
        let mut raw = ctx.input(|i| i.raw.clone());
        if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some()
            && self.windows.len() == 1
            && let Ok(flags) = std::env::var("SHOJI_PREVIEW")
        {
            for flag in flags.split(',') {
                match flag {
                    "--settings" | "--notepad" | "--shell" => self.open(ctx, flag, None),
                    "--town" | "--bots" | "--mail" | "--party" => {
                        let p = Settings::default()
                            .profiles
                            .into_iter()
                            .find(|p| p.kind.title() == suite::service(flag).unwrap().0);
                        self.open(ctx, flag, p);
                    }
                    flag if instruments::TOOLS.iter().any(|(_, f)| *f == flag) => {
                        self.open(ctx, flag, None)
                    }
                    "menu" => self.menu = Some(Menu::Start),
                    "styles" => self.menu = Some(Menu::Styles),
                    _ => {}
                }
            }
        }
        let quit = raw.viewport().close_requested();
        if raw
            .events
            .iter()
            .any(|e| matches!(e, Event::PointerMoved(_)))
        {
            self.selection = None;
        }
        self.keyboard(ctx, &mut raw);
        self.arrange();
        let (mouse, pressed, down, double) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.any_pressed(),
                i.pointer.any_down(),
                i.pointer.button_double_clicked(PointerButton::Primary),
            )
        });
        if !raw.dropped_files.is_empty()
            && let Some(i) = mouse.and_then(|pos| self.pick(pos))
        {
            let key = self.windows[i].place.id.clone();
            self.focus(&key);
        }
        if pressed && let Some(pos) = mouse {
            self.press(ctx, pos, false);
        }
        if let Some(pos) = mouse {
            if double
                && self.capture.is_none()
                && self.menu.is_none()
                && self.work.contains(pos)
                && self.pick(pos).is_none_or(|i| {
                    self.windows[i].cap().contains(pos)
                        && !chrome::controls(self.windows[i].cap())
                            .iter()
                            .any(|r| r.contains(pos))
                })
            {
                self.press(ctx, pos, true);
            }
            self.drag_to(pos);
        }
        self.arrange();
        let ppp = ctx.pixels_per_point();
        for w in &mut self.windows {
            let at = w.body().min;
            w.rect = w.rect.translate((at * ppp).round() / ppp - at);
        }
        let skin = Skin::new(self.era);
        let p = ctx.layer_painter(LayerId::background());
        let desk = p.with_clip_rect(self.work);
        skin.background(&desk, self.work);
        let hover = mouse.filter(|_| self.menu.is_none());
        skin.shortcuts(&desk, self, hover);
        let mut pointer = None;
        if self.menu.is_none() && self.drag.is_none() && !self.chrome_press {
            if self.capture.is_some() {
                pointer = self.capture.clone();
            } else if let Some(pt) = mouse
                && let Some(i) = self.pick(pt)
            {
                let pane = &self.windows[i];
                if (pt.distance(pane.rect.max) < 15.
                    || pt.x >= pane.rect.right() - EDGE
                    || pt.y >= pane.rect.bottom() - EDGE)
                    && !self.tiles()
                    && !pane.place.zoom
                {
                    ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                } else if pane.body().contains(pt) {
                    pointer = Some(pane.id().to_owned());
                }
            }
        }
        if let Some(d) = &self.drag {
            ctx.set_cursor_icon(if d.resize {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::Grabbing
            });
        }
        let mut remove = vec![];
        let mut veto = None;
        let visible = self.order();
        let hidden = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, w)| w.place.minimized)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for i in hidden.into_iter().chain(visible) {
            let w = &mut self.windows[i];
            let focus = self.active.as_deref() == Some(w.id()) && self.menu.is_none();
            if !w.place.minimized {
                skin.window(&desk, w, focus, hover);
            }
            let route = surface::Route {
                body: w.body(),
                focus,
                pointer: pointer.as_deref() == Some(w.id()),
                close: w.closing || quit,
                hidden: w.place.minimized,
            };
            let visible = !route.hidden;
            let out = w.surface.draw(&desk, &raw, route, frame);
            if visible && !w.place.zoom && !self.tiled && self.era != Era::W1 {
                for dist in [6., 9., 12.] {
                    let b = w.rect.max - vec2(2., 2.);
                    desk.line_segment(
                        [b - vec2(dist, 0.), b - vec2(0., dist)],
                        Stroke::new(1_f32, Color32::DARK_GRAY),
                    );
                }
            }
            if out.veto {
                veto = Some(w.id().to_owned());
            } else if out.close || w.closing {
                remove.push(w.id().to_owned());
            }
            w.closing = false;
            if out.minimize {
                self.bus.send(Action::Minimize(w.id().into()));
            }
            if out.zoom {
                self.bus.send(Action::Zoom(w.id().into()));
            }
        }
        if let Some(id) = veto {
            if quit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            self.focus(&id);
            ctx.request_repaint();
        }
        for id in remove {
            if let Some(i) = self.index(&id) {
                let mut w = self.windows.remove(i);
                w.surface.release(ctx);
                self.tasks.retain(|k| k != &id);
                self.bus.0.lock().unwrap().open.remove(&id);
                if self.active.as_ref() == Some(&id) {
                    self.fallback();
                }
                ctx.request_repaint();
            }
        }
        self.paint_bar(&p, skin, mouse);
        if let Some((msg, start)) = &self.toast {
            if start.elapsed() < Duration::from_secs(4) {
                let at = self.work.center_bottom() - vec2(0., 29.);
                let text = p.layout_no_wrap(msg.clone(), FontId::proportional(14.), WHITE);
                let rect = Rect::from_center_size(at, text.size() + vec2(30., 16.));
                p.rect_filled(rect, 0., NAVY);
                p.galley(rect.min + vec2(15., 8.), text, WHITE);
                ctx.request_repaint_after(Duration::from_secs(4).saturating_sub(start.elapsed()));
            } else {
                self.toast = None;
            }
        }
        if !down {
            self.chrome_press = false;
            self.drag = None;
            self.capture = None;
        }
        self.dispatch(ctx);
    }
}
impl eframe::App for Desk {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.render(ctx, frame);
    }
}
