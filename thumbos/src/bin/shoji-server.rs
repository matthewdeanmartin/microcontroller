#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "shoji-server/admin.rs"]
mod admin;
#[path = "shoji-server/devices.rs"]
mod devices;
#[path = "shoji-server/dos.rs"]
mod dos;
#[path = "shoji-server/manager.rs"]
mod manager;
use manager::fusuma;
#[path = "shoji-server/instruments.rs"]
mod instruments;
#[path = "shoji-server/metrics.rs"]
mod metrics;
#[path = "shoji-server/player.rs"]
mod player;
#[path = "shoji-server/remote.rs"]
mod remote;
#[path = "shoji-server/retro.rs"]
mod retro;
#[path = "shoji-server/sre.rs"]
mod sre;
#[path = "shoji-server/suite.rs"]
mod suite;
#[path = "shoji-server/transfers.rs"]
mod transfers;
#[path = "shoji-server/utilities.rs"]
mod utilities;
use retro::Era;
#[path = "shoji-server/theme.rs"]
mod theme;
#[path = "shoji-server/worker.rs"]
mod worker;
use eframe::egui::{self, *};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
    time::{Duration, Instant},
};
use theme::*;
use thumbos::protocol::{Action, Event as Command, PAGE, PORT, Reply, View};
use worker::*;

fn main() -> eframe::Result {
    let Some(_instance) = manager::instance() else {
        return Ok(());
    };
    if let Some(mode) = std::env::args()
        .skip(1)
        .find(|a| utilities::tools().any(|(_, flag)| a == flag))
    {
        return utilities::launch(&mode);
    }
    if std::env::args().any(|a| a == "--devices") {
        return devices::launch();
    }
    if std::env::args().any(|a| a == "--transfers") {
        return transfers::launch();
    }
    if std::env::args().any(|a| matches!(a.as_str(), "--manager" | "--desktop")) {
        return fusuma::launch();
    }
    if std::env::args().any(|a| a == "--native-manager") {
        return manager::launch();
    }
    if let Some(mode) = std::env::args().find(|a| suite::service(a).is_some()) {
        return suite::launch(mode);
    }
    let _bridge = manager::bridge();
    if std::env::args().any(|a| a == "--sre") {
        return sre::launch();
    }
    if std::env::args().any(|a| a == "--metrics") {
        return metrics::launch();
    }
    let storage = std::env::args().any(|a| a == "--storage");
    let title = if storage {
        "Documents  •  remoteStorage  —  Shoji"
    } else {
        "File Manager  •  thumbOS  —  Shoji"
    };
    let port = std::env::var("SHOJI_PORT").map_or(PORT, |p| p.parse().expect("Invalid SHOJI_PORT"));
    let opts = manager::options([1100., 720.], [870., 585.]);
    eframe::run_native(
        title,
        opts,
        Box::new(move |cc| {
            let mut app = Desktop::new(&cc.egui_ctx, storage, port);
            // eframe's screenshot feature captures the second frame, often before hello.
            if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
                for _ in 0..if storage { 1600 } else { 100 } {
                    app.receive();
                    if app.view.is_some() || !app.busy {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            Ok(Box::new(app))
        }),
    )
}

enum Dialog {
    Prompt(Command, String, String),
    Preview(String, String),
    Error(String),
}
#[derive(Default)]
struct Login {
    import: Option<std::path::PathBuf>,
    user: String,
    password: String,
}
struct Desktop {
    player: player::Launcher,
    copying: Option<Arc<std::sync::atomic::AtomicBool>>,
    login: Option<Login>,
    dos: dos::State,
    era: Era,
    tx: Sender<Task>,
    rx: Receiver<Update>,
    port: u16,
    view: Option<Arc<View>>,
    selected: String,
    search: String,
    status: String,
    dialog: Option<Dialog>,
    busy: bool,
    next_scan: Instant,
    minimized: bool,
    wide: bool,
}
impl Desktop {
    fn new(ctx: &Context, storage: bool, port: u16) -> Self {
        let era = Era::load();
        era.apply(ctx);
        let (tx, rx) = if storage {
            remote::spawn(ctx.clone())
        } else {
            spawn(ctx.clone(), port)
        };
        Desktop {
            player: Default::default(),
            copying: None,
            login: storage.then(Login::default),
            dos: Default::default(),
            era,
            tx,
            rx,
            port,
            view: None,
            selected: String::new(),
            search: String::new(),
            status: "Connecting…".into(),
            dialog: None,
            busy: true,
            next_scan: Instant::now(),
            minimized: false,
            wide: false,
        }
    }
    fn browser(&self, ctx: &Context) {
        ctx.open_url(OpenUrl::new_tab(if self.login.is_some() {
            fusuma::origin(ctx).unwrap_or_else(remote::origin)
        } else {
            format!("http://127.0.0.1:{}/", self.port)
        }))
    }
    fn open_other(&mut self, ctx: &Context) {
        self.launch_app(
            ctx,
            if self.login.is_none() {
                Some("--storage")
            } else {
                None
            },
        );
    }
    fn open_metrics(&mut self, ctx: &Context) {
        self.launch_app(ctx, Some("--metrics"));
    }
    fn launch_app(&mut self, ctx: &Context, arg: Option<&str>) {
        if fusuma::shortcut(ctx, arg.unwrap_or("--chonkster")) {
            return;
        }
        let result = std::env::current_exe().and_then(|exe| {
            let mut c = manager::gui_command(exe);
            if let Some(arg) = arg {
                c.arg(arg);
            }
            c.env_remove("EFRAME_SCREENSHOT_TO")
                .env_remove("SHOJI_WINDOW")
                .spawn()
        });
        if let Err(e) = result {
            self.status = format!("Could not launch window. {e}");
        }
    }
    fn sign_in(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(TEAL))
            .show(ctx, |ui| {
                let rect = Rect::from_center_size(ui.max_rect().center(), vec2(476., 288.));
                ui.painter()
                    .rect_filled(rect.translate(vec2(6., 6.)), 0., BLACK);
                ui.painter().rect_filled(rect, 0., SILVER);
                bevel(ui.painter(), rect, false);
                let mut ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(rect.shrink(6.))
                        .layout(Layout::top_down(Align::Min)),
                );
                Frame::NONE.fill(NAVY).inner_margin(6).show(&mut ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("remoteStorage   •   Household Documents")
                            .color(WHITE)
                            .strong()
                            .size(17.),
                    );
                });
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.add_space(14.);
                    ui.vertical(|ui| {
                        ui.set_width(430.);
                        ui.monospace(fusuma::origin(ctx).unwrap_or_else(remote::origin));
                        ui.add_space(9.);
                        let login = self.login.as_mut().unwrap();
                        let mut submit = false;
                        ui.add_enabled_ui(!self.busy, |ui| {
                            let user = ui
                                .horizontal(|ui| {
                                    ui.add_sized(
                                        [90., 27.],
                                        Label::new("Account").halign(Align::Min),
                                    );
                                    ui.add(
                                        TextEdit::singleline(&mut login.user).desired_width(302.),
                                    )
                                })
                                .inner;
                            ui.horizontal(|ui| {
                                ui.add_sized([90., 27.], Label::new("Password").halign(Align::Min));
                                let pass = ui.add(
                                    TextEdit::singleline(&mut login.password)
                                        .password(true)
                                        .desired_width(302.),
                                );
                                if user.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                    pass.request_focus();
                                }
                                submit =
                                    pass.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            });
                        });
                        ui.add_space(12.);
                        ui.add_sized(
                            [426., 55.],
                            Label::new(&self.status).wrap().halign(Align::Min),
                        );
                        ui.separator();
                        ui.add_space(7.);
                        let can_login = !self.busy
                            && !login.user.trim().is_empty()
                            && !login.password.is_empty();
                        ui.horizontal(|ui| {
                            submit |= button(ui, "Sign in", can_login).clicked();
                            if button(ui, "Open manager", true).clicked() {
                                self.browser(ctx);
                            }
                            if button(ui, "File Manager ↗", true).clicked() {
                                self.open_other(ctx);
                            }
                        });
                        if submit && can_login {
                            let login = self.login.as_mut().unwrap();
                            let task = Task::Login(
                                login.user.trim().into(),
                                std::mem::take(&mut login.password),
                            );
                            self.send(task);
                        }
                    });
                });
            });
    }
    fn send(&mut self, t: Task) {
        if !self.busy && self.tx.send(t).is_ok() {
            self.busy = true;
            self.status = "Working…".into();
        }
    }
    fn act(&mut self, e: Command) {
        if e.op == "open"
            && self
                .view
                .as_ref()
                .is_some_and(|v| player::playable(v, &e.name))
        {
            self.player.request(Some(&e.name));
            return;
        }
        if matches!(e.op.as_str(), "copy_sd" | "copy_flash") {
            if !self.busy
                && let Some(row) = self
                    .view
                    .as_ref()
                    .and_then(|v| v.rows.iter().find(|r| r.name == e.name && !r.folder))
            {
                let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.send(Task::Cross(e, row.bytes, stop.clone()));
                self.copying = Some(stop);
            }
            return;
        }
        if e.op == "import_as" {
            if let Some(path) = self.login.as_mut().and_then(|login| login.import.take()) {
                self.send(Task::Put(path, e.value));
            }
            return;
        }
        self.send(Task::Action(e));
    }
    fn import(&mut self, path: std::path::PathBuf) {
        if let Some(login) = self.login.as_mut() {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            login.import = Some(path);
            self.dialog = Some(Dialog::Prompt(
                Command::new("import_as"),
                "Import document".into(),
                name,
            ));
        } else {
            self.send(Task::Import(path));
        }
    }
    fn receive(&mut self) {
        while let Ok(update) = self.rx.try_recv() {
            self.busy = false;
            if !matches!(&update, Update::Progress(_)) {
                self.copying = None;
            }
            match update {
                Update::SignedOut(status) => {
                    if let Some(login) = self.login.as_mut() {
                        login.import = None;
                    }
                    self.view = None;
                    self.selected.clear();
                    self.search.clear();
                    self.dialog = None;
                    self.dos.reset_panes();
                    self.status = status;
                }
                Update::Progress(text) => {
                    self.busy = true;
                    self.status = text;
                }
                Update::Offline(text) => {
                    self.dos.reset_panes();
                    self.view = None;
                    self.dialog = None;
                    self.busy = true;
                    self.status = text;
                }
                Update::Panels {
                    active,
                    other,
                    swap,
                    error,
                } => {
                    self.dos.receive(&mut self.selected, other, swap);
                    self.search = active.filter.clone();
                    self.status = active.status.clone();
                    self.view = Some(Arc::from(active));
                    if let Some(message) = error {
                        self.dialog = Some(Dialog::Error(message));
                    }
                }
                Update::Reply(Reply::View(v)) => {
                    if !v.disk.mounted
                        || self
                            .view
                            .as_ref()
                            .is_some_and(|old| old.disk.sd != v.disk.sd)
                    {
                        self.dos.reset_panes();
                    }
                    if self.view.as_ref().is_none_or(|old| {
                        old.path != v.path || old.filter != v.filter || old.page != v.page
                    }) || !v.rows.iter().any(|r| r.name == self.selected)
                    {
                        self.selected.clear();
                    }
                    self.status = v.status.clone();
                    if self
                        .view
                        .as_ref()
                        .is_none_or(|old| old.filter != v.filter || old.path != v.path)
                    {
                        self.search = v.filter.clone();
                    }
                    self.view = Some(Arc::from(v));
                }
                Update::Reply(Reply::Error { message }) => {
                    self.status = "Command failed".into();
                    self.dialog = Some(Dialog::Error(message));
                }
                Update::Reply(Reply::Preview {
                    name,
                    text,
                    truncated,
                }) => {
                    self.status = "Text preview".into();
                    self.dialog = Some(Dialog::Preview(
                        if truncated {
                            format!("{name}  •  first 8 KiB")
                        } else {
                            name
                        },
                        text,
                    ));
                }
                _ => {}
            }
        }
    }
    fn run(&mut self, a: &Action) {
        let event = Command::item(&a.op, &self.selected);
        match a.input.as_str() {
            "name" | "rename" | "confirm" => {
                let value = if a.input == "rename" {
                    self.selected.clone()
                } else {
                    String::new()
                };
                self.dialog = Some(Dialog::Prompt(event, a.label.clone(), value));
            }
            "upload" => {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.import(path);
                }
            }
            "file" if a.op == "download" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(&self.selected)
                    .save_file()
                {
                    self.send(Task::Export(self.selected.clone(), path));
                }
            }
            _ => self.act(event),
        }
    }
    fn enabled(&self, v: &View, a: &Action) -> bool {
        if a.op == "delete" {
            return a.enabled && v.rows.iter().any(|r| r.name == self.selected && !r.folder);
        }
        let selection = match a.input.as_str() {
            "item" | "confirm" | "rename" => !self.selected.is_empty(),
            "file" => v.rows.iter().any(|r| r.name == self.selected && !r.folder),
            _ => true,
        };
        selection && a.enabled
    }
    fn actions(&mut self, ui: &mut Ui, v: &View, group: &str) {
        for a in v.actions.iter().filter(|a| a.group == group) {
            if button(ui, &a.label, self.enabled(v, a)).clicked() {
                self.run(a);
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, v: &View) {
        ui.set_width(182.);
        ui.strong("VOLUMES");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(23., 22.), Sense::hover());
            icon(ui, r.min, "disk");
            if ui
                .selectable_label(
                    !v.trash,
                    if self.login.is_some() {
                        "Documents (R:)"
                    } else {
                        if v.disk.sd {
                            "SD card (D:)"
                        } else {
                            "SSD   (S:)"
                        }
                    },
                )
                .clicked()
            {
                self.act(Command::new("root"));
            }
        });
        if self.login.is_none() && ui.selectable_label(v.trash, "Trash").clicked() {
            self.act(Command::new("bin"));
        }
        ui.separator();
        ui.strong(if self.login.is_some() {
            "ACCOUNT"
        } else {
            "DRIVE MANAGEMENT"
        });
        ui.label(if self.login.is_some() {
            &v.breadcrumbs[0]
        } else if !v.disk.mounted {
            "Ejected"
        } else if v.disk.read_only {
            "Mounted • read only"
        } else {
            "Mounted • writable"
        });
        for a in v.actions.iter().filter(|a| a.group == "Drive") {
            if button(ui, &a.label, a.enabled).clicked() {
                self.run(a);
            }
        }
        ui.separator();
        ui.small(if self.login.is_some() {
            "ACCOUNT QUOTA"
        } else if v.disk.on_device {
            if v.disk.sd {
                "SD CARD SPACE"
            } else {
                "P4 FLASH SPACE"
            }
        } else {
            "WINDOWS HOST SPACE"
        });
        ui.add(
            ProgressBar::new(1. - v.disk.free as f32 / v.disk.capacity.max(1) as f32)
                .fill(NAVY)
                .desired_height(12.),
        );
        ui.label(format!(
            "{} free of {}",
            bytes(v.disk.free),
            bytes(v.disk.capacity)
        ));
        ui.small(if v.disk.scan.is_empty() {
            "Scan usage to count stored files."
        } else {
            &v.disk.scan
        });
    }
    fn files(&mut self, ui: &mut Ui, v: &View) {
        ui.horizontal(|ui| {
            if button(ui, "Up", v.breadcrumbs.len() > 1).clicked() {
                self.act(Command {
                    size: v.breadcrumbs.len().saturating_sub(2) as u64,
                    ..Command::new("ancestor")
                });
            }
            if button(ui, "Refresh", true).clicked() {
                self.act(Command::new("refresh"));
            }
            let r = ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Filter by name")
                    .desired_width(170.),
            );
            if button(ui, "Find", v.disk.mounted).clicked()
                || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                self.act(Command::new("search").with(&self.search));
            }
            if !v.filter.is_empty() && button(ui, "Clear", true).clicked() {
                self.act(Command::new("search"));
            }
        });
        ui.add(egui::Label::new(RichText::new(&v.path).strong().color(NAVY)).truncate())
            .on_hover_text(&v.path);
        let h = (ui.available_height() - 38.).max(90.);
        let w = ui.available_width();
        ui.allocate_ui(vec2(w, h), |ui| {
            ui.set_max_size(vec2(w, h));
            let bounds = Rect::from_min_size(ui.cursor().min, vec2(w, h));
            ui.painter().rect_filled(bounds, 0., WHITE);
            bevel(ui.painter(), bounds, true);
            let x = bounds.left() + 3.;
            let width = w - 18.;
            let columns = |p: &Painter, y: f32, fields: [&str; 3], fg: Color32| {
                for (i, (f, start, end)) in fields
                    .iter()
                    .zip([0., 0.57, 0.79])
                    .zip([0.57, 0.79, 1.])
                    .map(|((f, a), b)| (f, a, b))
                    .enumerate()
                {
                    let left = x + width * start + if i == 0 { 36. } else { 0. };
                    let clip = Rect::from_min_max(
                        pos2(left, y - 14.),
                        pos2(x + width * end - 5., y + 14.),
                    );
                    p.with_clip_rect(clip).text(
                        pos2(left, y),
                        Align2::LEFT_CENTER,
                        *f,
                        FontId::proportional(15.),
                        fg,
                    );
                }
            };
            let (head, _) = ui.allocate_exact_size(vec2(w, 26.), Sense::hover());
            ui.painter()
                .rect_filled(head.shrink(2.), 0., Color32::from_gray(224));
            columns(
                ui.painter(),
                head.center().y,
                ["Name", "Type", "Size"],
                BLACK,
            );
            ScrollArea::vertical()
                .id_salt((&v.path, v.page, &v.filter))
                .auto_shrink([false, false])
                .max_height(h - 34.)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    if v.rows.is_empty() {
                        ui.add_space(30.);
                        ui.vertical_centered(|ui| {
                            ui.label(if !v.disk.mounted {
                                "Volume ejected. Select Mount to reconnect."
                            } else if !v.filter.is_empty() {
                                "No matching names"
                            } else {
                                "Empty folder"
                            });
                        });
                    }
                    for r in &v.rows {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(width, 31.), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        if response.double_clicked() && !v.trash && self.selected == r.name {
                            self.act(Command::item("open", &r.name));
                        }
                        if response.clicked() {
                            self.selected = r.name.clone();
                        }
                        let selected = self.selected == r.name;
                        if selected || response.hovered() {
                            ui.painter().rect_filled(
                                rect.translate(vec2(3., 0.)),
                                0.,
                                if selected {
                                    NAVY
                                } else {
                                    Color32::from_rgb(219, 241, 242)
                                },
                            );
                        }
                        icon(
                            ui,
                            pos2(x + 6., rect.center().y - 10.),
                            if r.folder { "folder" } else { "file" },
                        );
                        let size = if r.folder {
                            String::new()
                        } else {
                            bytes(r.bytes)
                        };
                        columns(
                            ui.painter(),
                            rect.center().y,
                            [&r.name, if r.folder { "Folder" } else { "File" }, &size],
                            if selected { WHITE } else { BLACK },
                        );
                        response.on_hover_text(&r.name);
                    }
                });
        });
        ui.horizontal(|ui| {
            if button(ui, "Prev", v.page > 0).clicked() {
                self.act(Command::new("prev"));
            }
            ui.label(format!(
                "{} / {}",
                v.page + 1,
                v.total.div_ceil(PAGE).max(1)
            ));
            if button(ui, "Next", (v.page + 1) * PAGE < v.total).clicked() {
                self.act(Command::new("next"));
            }
            ui.label(format!("{} items", v.total));
            ui.add(Label::new(&v.clipboard).truncate());
        });
    }
    fn window(&mut self, ui: &mut Ui, v: &View) {
        if !fusuma::embedded(ui.ctx()) {
            let top = Frame::NONE.fill(NAVY).inner_margin(5).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "  {}    —    {}",
                            v.title,
                            if self.login.is_some() {
                                "remoteStorage"
                            } else if v.disk.on_device {
                                "Chonkster"
                            } else {
                                "Simulator"
                            }
                        ))
                        .strong()
                        .color(WHITE)
                        .size(17.),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, if self.wide { "Restore" } else { "Maximize" }, true)
                            .clicked()
                        {
                            self.wide = !self.wide;
                        }
                        if button(ui, "Minimize", true).clicked() {
                            self.minimized = true;
                        }
                    });
                });
            });
            top.response.on_hover_text("Shoji Classic");
        }
        ui.add_enabled_ui(!self.busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.actions(ui, v, "Folder");
                ui.separator();
                self.actions(ui, v, "Item");
            });
            ui.separator();
            let height = ui.available_height() - 34.;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), height),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(182., height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ScrollArea::vertical()
                                .max_height(height)
                                .show(ui, |ui| self.sidebar(ui, v));
                        },
                    );
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), height),
                        Layout::top_down(Align::Min),
                        |ui| self.files(ui, v),
                    );
                },
            );
        });
        ui.separator();
        ui.add(
            Label::new(format!(
                "  {}    |    {}    |    Drop a Windows file here to import",
                self.status,
                if self.login.is_some() {
                    "remoteStorage"
                } else if v.disk.on_device {
                    if v.disk.sd {
                        "P4 SD card"
                    } else {
                        "P4 internal flash"
                    }
                } else {
                    "Simulated SSD"
                }
            ))
            .truncate(),
        );
    }
    fn modal(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let result = Modal::new(Id::new("dialog")).show(ctx, |ui| {
            ui.set_width(410.);
            match &mut dialog {
                Dialog::Error(s) => {
                    ui.heading("File Manager");
                    ui.label(s.as_str());
                }
                Dialog::Preview(name, s) => {
                    ui.heading(name.as_str());
                    ScrollArea::vertical().max_height(330.).show(ui, |ui| {
                        ui.monospace(s.as_str());
                    });
                }
                Dialog::Prompt(e, label, value) => {
                    ui.heading(label.as_str());
                    let confirm = matches!(e.op.as_str(), "trash" | "delete");
                    if e.op == "delete" {
                        ui.label(format!(
                            "Delete “{}” from remoteStorage? This does not use the P4 Trash.",
                            e.name
                        ));
                    } else if confirm {
                        ui.label(format!("Move “{}” to Trash?", e.name));
                    } else {
                        ui.label(if e.op == "import_as" {
                            "Relative path, e.g. notes/today.txt. Public paths can be shared."
                        } else {
                            "Name"
                        });
                        ui.text_edit_singleline(value).request_focus();
                    }
                    if (confirm || !value.is_empty())
                        && (button(ui, label, true).clicked()
                            || ui.input(|i| i.key_pressed(Key::Enter)))
                    {
                        self.act(e.clone().with(value));
                        close = true;
                    }
                }
            }
            if button(
                ui,
                if matches!(dialog, Dialog::Prompt(..)) {
                    "Cancel"
                } else {
                    "Close"
                },
                true,
            )
            .clicked()
            {
                close = true;
            }
        });
        if !close && !result.should_close() {
            self.dialog = Some(dialog);
        }
    }
}
impl eframe::App for Desktop {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        manager::remember_position(ctx);
        self.render(ctx);
        self.player.poll(ctx, &mut self.status);
        if fusuma::embedded(ctx) {
            if std::mem::take(&mut self.minimized) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            if std::mem::take(&mut self.wide) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            if (self.copying.is_some() || self.busy && self.view.is_some())
                && ctx.input(|i| i.viewport().close_requested())
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.status = "Finish the current operation before closing.".into();
            }
        }
        if let Some(stop) = &self.copying {
            egui::Modal::new(Id::new("cross-copy")).show(ctx, |ui| {
                ui.heading("Copy between drives");
                ui.label(&self.status);
                ui.label("The original stays on this drive.");
                if ui.button("Cancel copy").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
    }
}
impl Desktop {
    fn render(&mut self, ctx: &Context) {
        self.receive();
        if let Some(era) = fusuma::era(ctx)
            && self.era != era
        {
            self.era = era;
            self.dos.close_menu();
        }
        if self.dialog.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::M)) {
            self.open_metrics(ctx);
        }
        if self.dialog.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::N)) {
            self.open_other(ctx);
        }
        if self.view.is_none() && self.login.is_some() {
            self.sign_in(ctx);
            return;
        }
        if self.dialog.is_none() {
            self.switch_style(ctx);
        }
        if self.era.dos() {
            self.dos_frame(ctx);
            return;
        }
        let view = self.view.clone();
        TopBottomPanel::top("desktop")
            .frame(Frame::NONE.fill(self.era.face()).inner_margin(7))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(23., 21.), Sense::hover());
                    icon(ui, r.min, "logo");
                    ui.label(RichText::new("thumbOS").strong().size(18.));
                    ui.separator();
                    if self
                        .era
                        .control(
                            ui,
                            if self.login.is_some() {
                                "Documents"
                            } else {
                                "File Manager"
                            },
                            view.is_some(),
                        )
                        .clicked()
                    {
                        self.minimized = false;
                    }
                    ui.add_enabled_ui(self.dialog.is_none(), |ui| self.picker(ui));
                    if self
                        .era
                        .control(
                            ui,
                            if self.login.is_some() {
                                "Files ↗"
                            } else {
                                "Storage ↗"
                            },
                            true,
                        )
                        .on_hover_text("Open the other application  •  Ctrl+N")
                        .clicked()
                    {
                        self.open_other(ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.era.control(ui, "Browser", true).clicked() {
                            self.browser(ctx);
                        }
                        if self
                            .era
                            .control(ui, "Metrics ↗", true)
                            .on_hover_text("HouseMetrics  •  Ctrl+M")
                            .clicked()
                        {
                            self.open_metrics(ctx);
                        }
                        if ui.available_width() > 76. {
                            ui.monospace(if self.login.is_some() {
                                "HTTPS"
                            } else if view.as_ref().is_some_and(|v| v.title.ends_with("Wi-Fi")) {
                                "Wi-Fi"
                            } else if view.as_ref().is_some_and(|v| v.disk.on_device) {
                                "USB"
                            } else if view.is_some() {
                                "LOCAL"
                            } else {
                                "OFFLINE "
                            });
                        }
                    });
                });
            });
        if self.era.dos() {
            ctx.request_repaint();
            return;
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(self.era.wall()).inner_margin(
                if self.wide || fusuma::embedded(ctx) {
                    0
                } else {
                    self.era.margin()
                },
            ))
            .show(ctx, |ui| {
                if let Some(v) = view {
                    if self.minimized {
                        ui.vertical_centered(|ui| {
                            ui.add_space(80.);
                            if self.era.control(ui, "Restore", true).clicked() {
                                self.minimized = false;
                            }
                        });
                        return;
                    }
                    if !self.busy && self.dialog.is_none() {
                        if ctx.input(|i| i.key_pressed(Key::F5))
                            || v.disk.scanning && self.next_scan <= Instant::now()
                        {
                            self.act(Command::new("refresh"));
                            self.next_scan = Instant::now() + Duration::from_millis(500);
                        }
                        if v.disk.scanning {
                            ctx.request_repaint_after(Duration::from_millis(500));
                        }
                        if v.disk.mounted
                            && !v.trash
                            && !v.disk.read_only
                            && let Some(path) = ctx
                                .input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
                        {
                            self.import(path);
                        }
                    }
                    if self.era != Era::W95 {
                        self.retro(ui, &v);
                        return;
                    }
                    let rect = ui.max_rect();
                    ui.painter()
                        .rect_filled(rect.translate(vec2(5., 5.)), 0., BLACK);
                    ui.painter().rect_filled(rect, 0., SILVER);
                    bevel(ui.painter(), rect, false);
                    Frame::NONE
                        .inner_margin(6)
                        .show(ui, |ui| self.window(ui, &v));
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(120.);
                        ui.heading(RichText::new("Waiting for Chonkster…").color(WHITE));
                        ui.label(
                            RichText::new(format!(
                                "Start thumbos-sim on port {}. Retrying automatically.",
                                self.port
                            ))
                            .color(WHITE),
                        );
                        ui.label(RichText::new(&self.status).color(WHITE));
                    });
                }
            });
        self.modal(ctx);
    }
}
#[cfg(test)]
#[path = "shoji-server/style_tests.rs"]
mod style_tests;
