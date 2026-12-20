//! Small native Shoji tools. No blocking network operations on the UI thread.
use super::*;
use admin::*;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, fs, sync::mpsc};
use thumbos::{
    desk::{self, Board, Resources},
    protocol::{Disk, Row},
    transport::Result,
};

#[path = "utilities/cleanup.rs"]
mod cleanup;
pub(super) fn tools() -> impl Iterator<Item = (&'static str, &'static str)> {
    TOOLS
        .into_iter()
        .chain(thumbos::sdk::APPS.iter().map(|app| (app.name, app.flag)))
        .chain(instruments::TOOLS)
}
const TOOLS: [(&str, &str); 6] = [
    ("Notepad", "--notepad"),
    ("System Monitor", "--monitor"),
    ("Temperature", "--temperature"),
    ("Settings", "--settings"),
    ("Storage Cleanup", "--cleanup"),
    ("Command Window", "--shell"),
];

pub(super) fn launch(arg: &str) -> eframe::Result {
    let name = tools().find(|(_, flag)| *flag == arg).unwrap().0;
    let mode = arg.to_string();
    let (size, min) = match arg {
        "--settings" => ([620., 460.], [560., 410.]),
        "--temperature" => ([600., 395.], [490., 360.]),
        "--monitor" => ([780., 560.], [650., 490.]),
        _ => ([850., 545.], [660., 430.]),
    };
    eframe::run_native(
        &format!("{name}  —  Shoji"),
        manager::options(size, min),
        Box::new(move |cc| Ok(create(&cc.egui_ctx, &mode))),
    )
}
pub(super) fn create(ctx: &Context, mode: &str) -> Box<dyn eframe::App> {
    setup(ctx);
    if instruments::TOOLS.iter().any(|(_, f)| *f == mode) {
        return instruments::create(ctx, mode);
    }
    let prefs = Prefs::load();
    let app: Box<dyn eframe::App> = match mode {
        "--notepad" => Box::new(Note::new(&prefs)),
        "--settings" => Box::new(Settings {
            prefs,
            era: fusuma::era(ctx).unwrap_or_else(Era::load),
            status: if fusuma::embedded(ctx) {
                "Apply a style to all open windows.".into()
            } else {
                "Changes apply to newly opened windows.".into()
            },
        }),
        "--shell" => Box::new(Shell::new()),
        "--cleanup" => Box::new(cleanup::Cleanup::default()),
        flag if let Some(app) = thumbos::sdk::APPS.iter().find(|a| a.flag == flag) => {
            Box::new(Panel::new(app))
        }
        _ => {
            let mut app = Monitor::new(mode == "--temperature", prefs);
            if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
                app.sample(ctx);
                if let Some(rx) = app.work.0.take()
                    && let Ok(r) = rx.recv_timeout(Duration::from_secs(25))
                {
                    app.accept(r);
                }
            }
            Box::new(app)
        }
    };
    app
}
struct Work<T>(Option<Receiver<Result<T>>>);
impl<T: Send + 'static> Work<T> {
    fn busy(&self) -> bool {
        self.0.is_some()
    }
    fn run(&mut self, ctx: &Context, f: impl FnOnce() -> Result<T> + Send + 'static) {
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.0 = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &Context) -> Option<Result<T>> {
        if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
            return Some(
                self.0
                    .take()?
                    .recv_timeout(Duration::from_secs(12))
                    .unwrap_or_else(|_| Err("Preview timed out.".into())),
            );
        }
        let r = match self.0.as_ref()?.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err("Worker stopped.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(180));
                return None;
            }
        };
        self.0 = None;
        Some(r)
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Prefs {
    fahrenheit: bool,
    interval: u64,
    sd: bool,
    font: u32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            fahrenheit: false,
            interval: 10,
            sd: false,
            font: 16,
        }
    }
}
impl Prefs {
    fn load() -> Self {
        let mut p: Self = fs::read(manager::home().join("utilities.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        p.interval = p.interval.clamp(5, 120);
        p.font = p.font.clamp(12, 26);
        p
    }
}
struct Settings {
    prefs: Prefs,
    era: Era,
    status: String,
}
impl Settings {
    fn apply(&self) -> std::io::Result<()> {
        manager::save("utilities.json", &self.prefs)?;
        let file = Era::preference();
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, self.era.id())
    }
    fn content(&mut self, ui: &mut Ui) {
        section(ui, "Desktop preferences");
        ui.horizontal(|ui| {
            ui.add_sized([186., 29.], Label::new("Desktop style"));
            ComboBox::from_id_salt("style")
                .width(200.)
                .selected_text(self.era.id())
                .show_ui(ui, |ui| {
                    for e in Era::ALL {
                        ui.selectable_value(&mut self.era, e, e.id());
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.add_sized([186., 29.], Label::new("New notes"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.prefs.sd, false, "Flash");
                ui.radio_value(&mut self.prefs.sd, true, "SD card");
            });
        });
        ui.horizontal(|ui| {
            ui.add_sized([186., 29.], Label::new("Notepad type size"));
            ui.add(Slider::new(&mut self.prefs.font, 12..=26).suffix(" px"));
        });
        ui.horizontal(|ui| {
            ui.add_sized([186., 29.], Label::new("Monitor refresh"));
            ui.add(Slider::new(&mut self.prefs.interval, 5..=120).suffix(" sec"));
        });
        ui.horizontal(|ui| {
            ui.add_sized([186., 29.], Label::new("Temperature"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.prefs.fahrenheit, false, "Celsius");
                ui.radio_value(&mut self.prefs.fahrenheit, true, "Fahrenheit");
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            if button(ui, "Apply", true).clicked() {
                self.status = match self.apply() {
                    Ok(()) if fusuma::change_era(ui.ctx(), self.era) => {
                        "Style applied. Other preferences apply to new windows.".into()
                    }
                    Ok(()) => "Saved on this PC. Reopen windows to use the new settings.".into(),
                    Err(e) => e.to_string(),
                };
            }
            if button(ui, "Reset defaults", true).clicked() {
                self.prefs = Prefs::default();
                self.era = Era::W95;
                self.status = "Defaults selected. Click Apply to save.".into();
            }
        });
    }
}
impl eframe::App for Settings {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        console(
            ctx,
            "Settings    •    This desktop",
            &self.status.clone(),
            |ui| self.content(ui),
        )
    }
}

enum NoteResult {
    Opened(String, String),
    Saved(String, String),
    Folder(String, Vec<Row>),
}
enum Discard {
    Close,
    New,
    Open(String),
}
struct Note {
    path: String,
    loaded: String,
    baseline: String,
    revision: Option<String>,
    text: String,
    default_path: String,
    work: Work<NoteResult>,
    status: String,
    confirm: Option<Discard>,
    folder: Option<(String, Vec<Row>)>,
    font: f32,
}
impl Note {
    fn new(prefs: &Prefs) -> Self {
        let path = format!("/{}/Untitled.txt", if prefs.sd { "sd" } else { "flash" });
        Self {
            default_path: path.clone(),
            path,
            loaded: String::new(),
            baseline: String::new(),
            revision: None,
            text: String::new(),
            work: Work(None),
            status: "UTF-8  ·  Change the path to save a new copy.".into(),
            confirm: None,
            folder: None,
            font: prefs.font as f32,
        }
    }
    fn dirty(&self) -> bool {
        self.text != self.baseline
    }
    fn action(&mut self, ctx: &Context, action: Discard) {
        if self.dirty() {
            self.confirm = Some(action)
        } else {
            self.perform(ctx, action)
        }
    }
    fn perform(&mut self, ctx: &Context, action: Discard) {
        match action {
            Discard::Close => {
                self.baseline = self.text.clone();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Discard::New => {
                self.loaded.clear();
                self.text.clear();
                self.baseline.clear();
                self.revision = None;
                self.path = self.default_path.clone();
                self.status = "New document".into();
            }
            Discard::Open(path) => {
                self.status = "Opening…".into();
                self.work.run(ctx, move || {
                    let text = Board::connect()?.read(&path)?;
                    Ok(NoteResult::Opened(path, text))
                });
            }
        }
    }
    fn browse(&mut self, ctx: &Context, path: String) {
        self.status = "Reading directory…".into();
        self.work.run(ctx, move || {
            let rows = Board::connect()?.list(&path)?;
            Ok(NoteResult::Folder(path, rows))
        });
    }
    fn save(&mut self, ctx: &Context) {
        let path = match desk::resolve("/", &self.path) {
            Ok(p) => p,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        let prior = if path == self.loaded {
            self.revision.clone()
        } else {
            None
        };
        let text = self.text.clone();
        self.status = "Saving and reading back…".into();
        self.work.run(ctx, move || {
            let revision = Board::connect()?.save(&path, &text, prior.as_deref())?;
            Ok(NoteResult::Saved(path, revision))
        });
    }
    fn content(&mut self, ui: &mut Ui) {
        let idle = !self.work.busy();
        let save = idle
            && self.text.len() <= desk::NOTE_LIMIT
            && (self.path != self.loaded || self.dirty());
        ui.horizontal(|ui| {
            if button(ui, "New", idle).clicked() {
                self.action(ui.ctx(), Discard::New)
            }
            if button(ui, "Browse…", idle).clicked() {
                self.browse(
                    ui.ctx(),
                    desk::resolve("/", &format!("{}/..", self.path)).unwrap_or_else(|_| "/".into()),
                );
            }
            ui.add_enabled(
                idle,
                TextEdit::singleline(&mut self.path)
                    .desired_width((ui.available_width() - 172.).max(110.))
                    .font(TextStyle::Monospace),
            );
            if button(ui, "Open", idle).clicked() {
                match desk::resolve("/", &self.path) {
                    Ok(path) => self.action(ui.ctx(), Discard::Open(path)),
                    Err(e) => self.status = e.to_string(),
                }
            }
            if button(
                ui,
                if self.loaded == self.path {
                    "Save"
                } else {
                    "Save As"
                },
                save,
            )
            .clicked()
                || (save && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)))
            {
                self.save(ui.ctx())
            }
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if self.dirty() { "Modified" } else { "UTF-8" })
                    .strong()
                    .color(NAVY),
            );
            ui.label(format!(
                "{} lines   ·   {} / 65,536 bytes",
                self.text.lines().count().max(1),
                self.text.len()
            ));
            if self.text.len() > desk::NOTE_LIMIT {
                ui.colored_label(RED, "Too large to save");
            }
        });
        let rect = ui.available_rect_before_wrap();
        let dos = fusuma::era(ui.ctx()).is_some_and(|e| e.dos());
        ui.painter().rect_filled(
            rect,
            0.,
            if dos {
                Color32::from_rgb(0, 0, 155)
            } else {
                WHITE
            },
        );
        if dos {
            ui.painter().rect_stroke(
                rect.shrink(2.),
                0.,
                Stroke::new(1_f32, Color32::LIGHT_BLUE),
                StrokeKind::Inside,
            );
        } else {
            bevel(ui.painter(), rect, true);
        }
        ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(7.)), |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let height = ui.available_height().max(290.);
                ui.add_enabled(
                    !self.work.busy(),
                    TextEdit::multiline(&mut self.text)
                        .desired_width(f32::INFINITY)
                        .min_size(vec2(ui.available_width(), height))
                        .text_color(if dos { WHITE } else { BLACK })
                        .font(FontId::monospace(self.font))
                        .frame(false),
                );
            });
        });
    }
}
impl eframe::App for Note {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(r) = self.work.poll(ctx) {
            match r {
                Ok(NoteResult::Opened(path, text)) => {
                    self.loaded = path.clone();
                    self.path = path;
                    self.revision = Some(desk::digest(text.as_bytes()));
                    self.baseline = text.clone();
                    self.text = text;
                    self.status = "Opened. Change the path for Save As.".into()
                }
                Ok(NoteResult::Saved(path, hash)) => {
                    self.loaded = path.clone();
                    self.path = path;
                    self.baseline = self.text.clone();
                    self.revision = Some(hash);
                    self.status = "Saved and verified on Chonkster.".into()
                }
                Ok(NoteResult::Folder(path, rows)) => {
                    self.folder = Some((path, rows));
                    self.status = "Choose a UTF-8 file up to 64 KiB.".into()
                }
                Err(e) => self.status = e.to_string(),
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && (self.dirty() || self.work.busy()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.work.busy() {
                self.confirm = Some(Discard::Close);
            }
        }
        console(
            ctx,
            "Notepad    •    Chonkster",
            &self.status.clone(),
            |ui| self.content(ui),
        );
        if let Some((path, rows)) = &self.folder {
            let mut next = None;
            let mut cancel = false;
            egui::Modal::new(Id::new("browse")).show(ctx, |ui| {
                ui.set_width(440.);
                ui.heading(path);
                ui.horizontal(|ui| {
                    if button(ui, "Up", path != "/").clicked() {
                        next = Some(("..".to_string(), true))
                    }
                    if button(ui, "Cancel", true).clicked() {
                        cancel = true
                    }
                });
                ScrollArea::vertical().max_height(225.).show(ui, |ui| {
                    for row in rows {
                        let name = if row.folder {
                            format!("[ {} ]", row.name)
                        } else {
                            row.name.clone()
                        };
                        if ui
                            .add_enabled(
                                row.folder || row.bytes <= desk::NOTE_LIMIT as u64,
                                Button::selectable(false, name),
                            )
                            .clicked()
                        {
                            next = Some((row.name.clone(), row.folder))
                        }
                    }
                });
            });
            if let Some((name, folder)) = next {
                let path = desk::resolve(path, &name);
                self.folder = None;
                match path {
                    Ok(p) if folder => self.browse(ctx, p),
                    Ok(p) => self.action(ctx, Discard::Open(p)),
                    Err(e) => self.status = e.to_string(),
                }
            } else if cancel {
                self.folder = None;
            }
        }
        if self.confirm.is_some() {
            egui::Modal::new(Id::new("discard")).show(ctx, |ui| {
                ui.heading("Discard unsaved changes?");
                ui.horizontal(|ui| {
                    if button(ui, "Keep editing", true).clicked() {
                        self.confirm = None
                    }
                    if button(ui, "Discard", true).clicked()
                        && let Some(action) = self.confirm.take()
                    {
                        self.perform(ctx, action)
                    }
                });
            });
        }
    }
}

struct Sample {
    info: Resources,
    disks: Vec<(&'static str, Option<Disk>)>,
}
struct Monitor {
    temperature: bool,
    prefs: Prefs,
    interval: Instant,
    history: VecDeque<Resources>,
    disks: Vec<(&'static str, Option<Disk>)>,
    work: Work<Sample>,
    status: String,
    paused: bool,
}
impl Monitor {
    fn new(temperature: bool, prefs: Prefs) -> Self {
        Self {
            temperature,
            prefs,
            interval: Instant::now(),
            history: VecDeque::new(),
            disks: vec![],
            work: Work(None),
            status: "Reading Chonkster…".into(),
            paused: false,
        }
    }
    fn sample(&mut self, ctx: &Context) {
        let temp = self.temperature;
        self.work.run(ctx, move || {
            let api = Board::connect()?;
            let info = api.resources()?;
            let mut disks = vec![];
            if !temp {
                for (name, v) in [("Internal flash", "/flash"), ("SD card", "/sd")] {
                    disks.push((name, api.disk(v).ok()));
                }
            }
            Ok(Sample { info, disks })
        });
    }
    fn plot(&self, ui: &mut Ui, values: &[f32], height: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 0., Color32::from_rgb(0, 23, 26));
        bevel(p, rect, true);
        let inside = rect.shrink(6.);
        let stroke = Stroke::new(1.0_f32, Color32::from_rgb(2, 70, 65));
        for i in 0..=24 {
            let x = inside.left() + inside.width() * i as f32 / 24.;
            p.vline(x, inside.y_range(), stroke);
        }
        for i in 0..=6 {
            let y = inside.top() + inside.height() * i as f32 / 6.;
            p.hline(inside.x_range(), y, stroke);
        }
        let low = values.iter().copied().fold(f32::INFINITY, f32::min);
        let high = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let scale = (high - low).max(if self.temperature { 4. } else { 8192. });
        let points = values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                pos2(
                    inside.right() - (values.len() - 1 - i) as f32 * inside.width() / 59.,
                    inside.center().y
                        - (value - (low + high) / 2.) / scale * inside.height() * 0.87,
                )
            })
            .collect::<Vec<_>>();
        let lime = Color32::from_rgb(92, 255, 128);
        if let Some(&last) = points.last() {
            p.circle_filled(last, 3., lime);
            p.add(Shape::line(points, Stroke::new(2.0_f32, lime)));
        }
    }
    fn temp(&self, c: f32) -> String {
        if self.prefs.fahrenheit {
            format!("{:.1} °F", c * 1.8 + 32.)
        } else {
            format!("{c:.1} °C")
        }
    }
    fn content(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if button(ui, "Refresh", !self.work.busy()).clicked() {
                self.sample(ui.ctx());
            }
            if button(ui, if self.paused { "Resume" } else { "Pause" }, true).clicked() {
                self.paused = !self.paused;
                self.interval = Instant::now();
            }
            ui.label(if self.paused {
                "Paused".into()
            } else {
                format!("Every {} s", self.prefs.interval)
            });
            if self.temperature {
                ui.checkbox(&mut self.prefs.fahrenheit, "Fahrenheit");
            }
        });
        let Some(info) = self.history.back() else {
            ui.separator();
            ui.label("Waiting for a reading from the P4…");
            return;
        };
        if self.temperature {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(
                        info.die_celsius
                            .map(|c| self.temp(c))
                            .unwrap_or_else(|| "Unavailable".into()),
                    )
                    .monospace()
                    .strong()
                    .color(NAVY)
                    .size(38.),
                );
                ui.label("ESP32-P4 die sensor");
            });
            let values = self
                .history
                .iter()
                .filter_map(|s| s.die_celsius)
                .collect::<Vec<_>>();
            self.plot(ui, &values, (ui.available_height() - 43.).max(84.));
            if !values.is_empty() {
                ui.monospace(format!(
                    "Low {}    High {}    Readings  {}",
                    self.temp(values.iter().copied().fold(f32::INFINITY, f32::min)),
                    self.temp(values.iter().copied().fold(f32::NEG_INFINITY, f32::max)),
                    values.len()
                ));
            }
        } else {
            section(
                ui,
                format!(
                    "Internal memory free    ·    {:.1} KiB",
                    info.internal.free as f32 / 1024.
                ),
            );
            self.plot(
                ui,
                &self
                    .history
                    .iter()
                    .map(|r| r.internal.free as f32)
                    .collect::<Vec<_>>(),
                (ui.available_height() - 252.).clamp(50., 160.),
            );
            ui.add_space(3.);
            ui.horizontal(|ui| {
                for h in ["Pool", "Free", "Minimum", "Largest block"] {
                    ui.add_sized(
                        [140., 20.],
                        Label::new(RichText::new(h).strong().color(NAVY)),
                    );
                }
            });
            for (label, h) in [
                ("Internal", &info.internal),
                ("DMA", &info.dma),
                ("PSRAM", &info.psram),
            ] {
                ui.horizontal(|ui| {
                    ui.add_sized([140., 20.], Label::new(label));
                    for n in [h.free, h.minimum, h.largest] {
                        ui.add_sized(
                            [140., 20.],
                            Label::new(
                                RichText::new(format!("{:.1} KiB", n as f64 / 1024.)).monospace(),
                            ),
                        );
                    }
                });
            }
            section(ui, "Storage");
            for (name, d) in &self.disks {
                ui.horizontal(|ui| {
                    ui.add_sized([110., 22.], Label::new(*name));
                    if let Some(d) = d
                        && d.mounted
                    {
                        let used = 1. - d.free as f32 / d.capacity.max(1) as f32;
                        ui.add(
                            ProgressBar::new(used.clamp(0., 1.))
                                .desired_width(125.)
                                .fill(NAVY)
                                .corner_radius(0.),
                        );
                        ui.monospace(format!(
                            "{:.1} / {:.1} MiB free",
                            d.free as f64 / 1048576.,
                            d.capacity as f64 / 1048576.
                        ));
                        if d.read_only {
                            ui.label("Read only");
                        }
                    } else {
                        ui.label("Offline");
                    }
                });
            }
        }
    }
}
impl Monitor {
    fn accept(&mut self, r: Result<Sample>) {
        self.interval = Instant::now() + Duration::from_secs(self.prefs.interval);
        match r {
            Ok(s) => {
                let t = s.info.uptime_seconds;
                if self
                    .history
                    .back()
                    .is_some_and(|sample| sample.uptime_seconds > t)
                {
                    self.history.clear();
                }
                self.status = format!(
                    "Chonkster    ·    Uptime {}h {:02}m {:02}s    ·    Latest sample",
                    t / 3600,
                    (t / 60) % 60,
                    t % 60
                );
                self.disks = s.disks;
                if self.history.len() == 60 {
                    self.history.pop_front();
                }
                self.history.push_back(s.info);
            }
            Err(e) => self.status = format!("No new reading. {e}"),
        }
    }
}
impl eframe::App for Monitor {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(r) = self.work.poll(ctx) {
            self.accept(r);
        }
        if !self.paused && !self.work.busy() && Instant::now() >= self.interval {
            self.sample(ctx)
        }
        let title = if self.temperature {
            "Temperature    •    Chonkster"
        } else {
            "System Monitor    •    Chonkster"
        };
        console(ctx, title, &self.status.clone(), |ui| self.content(ui));
        if !self.paused {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}

enum ResponseLine {
    Print(String, String),
    Completion(String, String),
}
struct Shell {
    cwd: String,
    line: String,
    history: Vec<String>,
    index: usize,
    draft: String,
    output: String,
    work: Work<ResponseLine>,
    focus: bool,
}
impl Shell {
    fn new() -> Self {
        Self {
            cwd: "/".into(),
            line: String::new(),
            history: vec![],
            index: 0,
            draft: String::new(),
            output: "Shoji command window   /   Chonkster\n\n".to_owned() + desk::HELP,
            work: Work(None),
            focus: true,
        }
    }
    fn append(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.output.push('\n');
        self.output.push_str(text);
        if self.output.len() > 131072 {
            let cut = self.output.ceil_char_boundary(self.output.len() - 131072);
            self.output.drain(..cut);
        }
    }
    fn submit(&mut self, ctx: &Context) {
        let line = std::mem::take(&mut self.line);
        self.focus = true;
        if line.trim().is_empty() {
            return;
        }
        self.append(&format!("\n{} $ {line}", self.cwd));
        if self.history.last() != Some(&line) {
            self.history.push(line.clone());
        }
        if self.history.len() > 128 {
            self.history.remove(0);
        }
        self.index = self.history.len();
        self.draft.clear();
        match line.trim() {
            "history" => self.append(
                &self
                    .history
                    .iter()
                    .enumerate()
                    .map(|(i, s)| format!("{:3}  {s}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            "clear" => self.output.clear(),
            "exit" => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {
                let mut cwd = self.cwd.clone();
                self.work.run(ctx, move || {
                    let result = desk::execute(&mut cwd, &desk::words(&line)?)?;
                    Ok(ResponseLine::Print(cwd, result))
                });
            }
        }
    }
    fn recall(&mut self, up: bool) {
        if self.index == self.history.len() {
            self.draft = self.line.clone();
        }
        self.index = if up {
            self.index.saturating_sub(1)
        } else {
            (self.index + 1).min(self.history.len())
        };
        self.line = self.history.get(self.index).unwrap_or(&self.draft).clone();
        self.focus = true;
    }
    fn content(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let busy = self.work.busy();
        let view = ui.available_rect_before_wrap();
        let output = view.with_max_y(view.bottom() - 42.);
        let dark = Color32::from_rgb(7, 16, 38);
        ui.painter().rect_filled(output, 0., dark);
        bevel(ui.painter(), output, true);
        ui.scope_builder(UiBuilder::new().max_rect(output.shrink(10.)), |ui| {
            ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                ui.add(
                    Label::new(
                        RichText::new(&self.output)
                            .monospace()
                            .color(Color32::from_rgb(204, 243, 222)),
                    )
                    .selectable(true)
                    .wrap(),
                );
            });
        });
        ui.scope_builder(
            UiBuilder::new().max_rect(view.with_min_y(output.bottom() + 8.)),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} $",
                            if self.cwd.len() > 36 {
                                "…"
                            } else {
                                &self.cwd
                            }
                        ))
                        .monospace()
                        .color(NAVY),
                    )
                    .on_hover_text(&self.cwd);
                    let id = ui.make_persistent_id("command");
                    let active = !busy && ctx.memory(|m| m.has_focus(id));
                    if active {
                        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                            self.recall(true);
                        }
                        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                            self.recall(false);
                        }
                        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                            let line = self.line.clone();
                            let cwd = self.cwd.clone();
                            self.work.run(&ctx, move || {
                                let (text, extra) = desk::complete(&line, &cwd)?;
                                Ok(ResponseLine::Completion(text, extra))
                            });
                        }
                    }
                    let input = ui.add_enabled(
                        !self.work.busy(),
                        TextEdit::singleline(&mut self.line)
                            .id(id)
                            .font(TextStyle::Monospace)
                            .desired_width(ui.available_width() - 80.),
                    );
                    if self.focus && !busy {
                        input.request_focus();
                        if let Some(mut state) = TextEdit::load_state(&ctx, id) {
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(
                                    egui::text::CCursor::new(self.line.chars().count()),
                                )));
                            state.store(&ctx, id);
                        }
                        self.focus = false;
                    }
                    if (button(ui, "Run", !self.work.busy()).clicked()
                        || (active && ctx.input(|i| i.key_pressed(Key::Enter))))
                        && !self.work.busy()
                    {
                        self.submit(&ctx)
                    }
                });
            },
        );
    }
}
impl eframe::App for Shell {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(r) = self.work.poll(ctx) {
            match r {
                Ok(ResponseLine::Print(path, output)) => {
                    self.cwd = path;
                    self.append(&output)
                }
                Ok(ResponseLine::Completion(line, extra)) => {
                    self.line = line;
                    self.append(&extra)
                }
                Err(e) => self.append(&format!("shoji: {e}")),
            }
            self.focus = true;
        }
        let status = if self.work.busy() {
            "Working…"
        } else {
            "Enter runs    ·    Up/Down history    ·    Tab completes    ·    Type help for commands"
        };
        console(ctx, "Command Window    •    Chonkster", status, |ui| {
            self.content(ui)
        });
    }
}

struct Panel {
    app: &'static thumbos::sdk::App,
    work: Work<thumbos::sdk::Screen>,
    screen: Option<thumbos::sdk::Screen>,
    action: usize,
    status: String,
    initial: bool,
}
impl Panel {
    fn new(app: &'static thumbos::sdk::App) -> Self {
        Self {
            app,
            work: Work(None),
            screen: None,
            action: 0,
            status: "Connecting…".into(),
            initial: true,
        }
    }
    fn refresh(&mut self, ctx: &Context, index: usize) {
        let app = self.app;
        self.action = index;
        self.screen = None;
        self.status = format!("Loading {}…", app.name);
        self.work
            .run(ctx, move || app.load(&Board::connect()?, index));
    }
}
impl eframe::App for Panel {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.initial {
            self.initial = false;
            self.refresh(ctx, 0);
        }
        if let Some(r) = self.work.poll(ctx) {
            match r {
                Ok(s) => {
                    self.screen = Some(s);
                    self.status = "Ready".into()
                }
                Err(e) => self.status = e.to_string(),
            }
        }
        console(
            ctx,
            &format!("{}    •    Chonkster", self.app.name),
            &self.status.clone(),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, caption) in self.app.actions.iter().enumerate() {
                        if button(ui, caption, !self.work.busy()).clicked() {
                            self.refresh(ctx, index)
                        }
                    }
                    if button(ui, "Refresh", !self.work.busy()).clicked() {
                        self.refresh(ctx, self.action)
                    }
                });
                if let Some(s) = &self.screen {
                    section(ui, &s.title);
                    paper(ui, |ui| {
                        for (label, value) in &s.rows {
                            row(ui, label, value, false, NAVY, None);
                        }
                    });
                } else {
                    ui.label(&self.status);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_recalls_previous_command_and_restores_draft() {
        let mut shell = Shell::new();
        shell.history = vec!["ls".into(), "pwd".into()];
        shell.index = 2;
        shell.line = "unfinished".into();
        shell.recall(true);
        assert_eq!(shell.line, "pwd");
        shell.recall(true);
        assert_eq!(shell.line, "ls");
        shell.recall(false);
        shell.recall(false);
        assert_eq!(shell.line, "unfinished");
    }
    #[test]
    fn new_note_requires_confirmation_when_modified() {
        let mut note = Note::new(&Prefs {
            sd: true,
            ..Prefs::default()
        });
        note.text = "Important".into();
        note.action(&Context::default(), Discard::New);
        assert!(note.path.starts_with("/sd/"));
        assert!(note.confirm.is_some());
        assert_eq!(note.text, "Important");
    }
    #[test]
    fn temperature_and_reboot_reset() {
        let mut monitor = Monitor::new(true, Prefs::default());
        monitor.prefs.fahrenheit = true;
        assert_eq!(monitor.temp(0.), "32.0 °F");
        let h = desk::Heap {
            free: 20,
            largest: 10,
            minimum: 19,
        };
        for t in (0..80).chain([0]) {
            monitor.accept(Ok(Sample {
                info: Resources {
                    internal: h.clone(),
                    dma: h.clone(),
                    psram: h.clone(),
                    uptime_seconds: t,
                    die_celsius: None,
                },
                disks: vec![],
            }));
            if t == 79 {
                assert_eq!(monitor.history.len(), 60);
            }
        }
        assert_eq!(monitor.history.len(), 1);
    }
}
