//! Service applications for Fusuma and standalone windows.
use super::*;
use admin::*;
use serde_json::{Value, json};
use thumbos::transport::Result;
#[path = "suite/bots.rs"]
mod bots;
#[path = "suite/client.rs"]
mod client;
#[path = "suite/mail.rs"]
mod mail;
#[path = "suite/served.rs"]
pub(crate) mod served;
#[path = "suite/town.rs"]
mod town;
use client::Api;
pub(super) fn service(flag: &str) -> Option<(&'static str, &'static str)> {
    Some(match flag {
        "--town" => ("TownSquare", "https://mastomini.local"),
        "--bots" => ("Bot Manager", "https://mastomini-bots.local"),
        "--party" => ("Party", "https://party.local"),
        "--served" => ("Shoji UI", ""),
        "--mail" => ("Post Office", "https://homemail.local"),
        _ => return None,
    })
}
pub(super) fn launch(mode: String) -> eframe::Result {
    let (title, base) = service(&mode).unwrap();
    let base = std::env::var("SHOJI_SERVICE").unwrap_or_else(|_| base.into());
    eframe::run_native(
        title,
        manager::options([1070., 720.], [850., 540.]),
        Box::new(move |cc| Ok(create(&cc.egui_ctx, &mode, base))),
    )
}
fn txt<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn enc(s: &str) -> String {
    const ESC: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(s, ESC).to_string()
}
fn click(ui: &mut Ui, label: &str) -> bool {
    button(ui, label, true).clicked()
}
fn edit(ui: &mut Ui, value: &mut String, hint: &str) -> bool {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    )
    .changed()
}
type ReplyJob = (&'static str, Api, Result<Value>);
struct Link {
    api: Option<Api>,
    pending: Option<Receiver<ReplyJob>>,
    status: String,
    owner: String,
    base: String,
    preview: bool,
}
impl Link {
    fn run(
        &mut self,
        label: &'static str,
        job: impl FnOnce(&mut Api) -> Result<Value> + Send + 'static,
    ) {
        let Some(mut api) = self.api.take() else {
            return;
        };
        self.status = format!("{label}…");
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let result = job(&mut api);
            let _ = tx.send((label, api, result));
        });
    }
}
enum Page {
    Bots(bots::Bots),
    Town(town::Town),
    Board(Box<served::BoardPage>),
    Mail(Box<mail::Mail>),
}
impl Page {
    fn full(flag: &str) -> Self {
        if flag == "--mail" {
            Self::Mail(Default::default())
        } else if flag == "--bots" {
            Self::Bots(Default::default())
        } else {
            Self::Town(Default::default())
        }
    }
    fn new(flag: &str) -> Self {
        match flag {
            "--town" | "--bots" | "--mail" if !fusuma::preview() => Self::Board(Default::default()),
            "--bots" => Self::Bots(Default::default()),
            "--town" => Self::Town(Default::default()),

            _ => Self::Mail(Default::default()),
        }
    }
    fn dirty(&self) -> bool {
        match self {
            Self::Bots(p) => p.dirty(),
            Self::Town(p) => p.dirty(),
            Self::Board(p) => p.dirty,
            Self::Mail(p) => p.dirty(),
        }
    }
    fn start(&mut self, l: &mut Link) {
        match self {
            Self::Bots(p) => p.start(l),
            Self::Town(p) => p.start(l),
            Self::Board(_) => l.run("Discover", served::discover),
            Self::Mail(p) => p.start(l),
        }
    }
    fn receive(&mut self, l: &mut Link, tag: &str, v: Value) -> Result<()> {
        match self {
            Self::Bots(p) => p.receive(l, tag, v),
            Self::Town(p) => p.receive(l, tag, v),
            Self::Board(p) => p.receive(l, tag, v),
            Self::Mail(p) => p.receive(l, tag, v),
        }
    }
    fn ui(&mut self, ui: &mut Ui, l: &mut Link) {
        match self {
            Self::Bots(p) => p.ui(ui, l),
            Self::Town(p) => p.ui(ui, l),
            Self::Board(p) => p.ui(l, &ui.ctx().clone(), ui),
            Self::Mail(p) => p.ui(ui, l),
        }
    }
}
struct Window {
    flag: String,
    page: Page,
    link: Link,
    name: String,
    secret: String,
    code: bool,
    discard: bool,
    closing: bool,
    expired: String,
}
pub(super) fn create(ctx: &Context, flag: &str, base: String) -> Box<dyn eframe::App> {
    setup(ctx);
    let preview = fusuma::preview();
    let api = Api::new(base.clone(), flag.into(), fusuma::ip(ctx), preview);
    let mut link = Link {
        owner: api.user.owner.clone(),
        base,
        preview,
        api: Some(api),
        pending: None,
        status: "Sign in to the household server.".into(),
    };
    if matches!(flag, "--party" | "--served") {
        return served::create(link);
    }
    let mut page = Page::new(flag);
    if !link.owner.is_empty() {
        page.start(&mut link);
    }
    Box::new(Window {
        flag: flag.into(),
        page,
        link,
        name: String::new(),
        secret: String::new(),
        code: false,
        discard: false,
        closing: false,
        expired: String::new(),
    })
}
impl Window {
    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.link.pending else { return };
        let (tag, api, result) = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            Err(_) => {
                self.link.pending = None;
                self.link.status = "Worker stopped. Reopen this window.".into();
                return;
            }
        };
        let l = &mut self.link;
        l.pending = None;
        if api.user.owner.is_empty() && !l.owner.is_empty() {
            if tag == "Sign out" || !self.page.dirty() {
                self.page = Page::new(&self.flag);
                self.expired.clear();
            } else {
                self.expired = l.owner.clone();
            }
        }
        l.owner.clone_from(&api.user.owner);
        l.api = Some(api);
        l.status = format!("{tag} complete");
        let r = result.and_then(|v| match tag {
            "Authorize" => {
                self.code = true;
                self.secret.clear();
                ctx.open_url(OpenUrl::new_tab(v.as_str().unwrap()));
                l.status = "Paste the single-use code from Mastomini.".into();
                Ok(())
            }
            "Sign in" => {
                if !self.expired.is_empty() && self.expired != l.owner {
                    self.page = Page::new(&self.flag);
                }
                if self.expired != l.owner {
                    self.page.start(l);
                }
                self.expired.clear();
                Ok(())
            }
            "Sign out" => Ok(()),
            _ => self.page.receive(l, tag, v),
        });
        if let Err(e) = r {
            if tag == "Discover" && matches!(self.page, Page::Board(_)) && !l.owner.is_empty() {
                self.page = Page::full(&self.flag);
                self.page.start(l);
            } else {
                l.status = e.to_string();
            }
        }
    }
    fn login(&mut self, ui: &mut Ui) {
        ui.add_space(25.);
        ui.vertical_centered(|ui| {
            ui.set_max_width(465.);
            section(ui, service(&self.flag).unwrap().0);
            ui.monospace(&self.link.base);
            if !self.expired.is_empty() {
                ui.label(format!(
                    "Sign back in as {} to resume your edits.",
                    self.expired
                ));
            }
            if self.flag == "--mail" {
                edit(ui, &mut self.name, "Household account");
            }
            if self.flag == "--town" {
                if button(ui, "Authorize in Mastomini…", !self.link.preview).clicked() {
                    self.link.run("Authorize", Api::authorize);
                }
                if self.code && click(ui, "Use an existing access token") {
                    self.code = false;
                    self.secret.clear();
                }
            }
            let hint = match self.flag.as_str() {
                "--town" if self.code => "Authorization code",
                "--town" => "Existing access token",

                _ => "Password",
            };
            let enter = ui
                .add(
                    TextEdit::singleline(&mut self.secret)
                        .password(true)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(Key::Enter));
            if let Some(api) = self.link.api.as_mut() {
                ui.checkbox(&mut api.remember, "Stay signed in until this desktop exits");
            }
            let ok = !self.secret.is_empty()
                && (self.flag != "--mail" || !self.name.trim().is_empty())
                && !self.link.preview;
            if (button(ui, "Sign in", ok).clicked() || enter) && ok {
                let (name, secret, code) = (
                    self.name.trim().to_string(),
                    std::mem::take(&mut self.secret),
                    self.code,
                );
                self.link
                    .run("Sign in", move |a| a.login(name, secret, code));
            }
        });
    }
}
impl eframe::App for Window {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let busy = self.link.pending.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.closing
            && (busy || self.page.dirty())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.discard = true;
        }
        let status = self.link.status.clone();
        console(ctx, service(&self.flag).unwrap().0, &status, |ui| {
            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(155, 194, 231);
            if self.discard {
                section(
                    ui,
                    if busy {
                        "Waiting for server…"
                    } else {
                        "Close window and discard unsaved edits?"
                    },
                );
                if button(ui, "Close window", !busy).clicked() {
                    self.closing = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if click(ui, "Go back") {
                    self.discard = false;
                }
                return;
            }
            ui.add_enabled_ui(!busy, |ui| {
                if self.link.owner.is_empty() {
                    self.login(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    if self.link.preview {
                        ui.strong("OFFLINE SAMPLE");
                    } else if button(ui, "Sign out", !self.page.dirty()).clicked() {
                        self.link.run("Sign out", Api::logout);
                    }
                    if matches!(self.flag.as_str(), "--town" | "--bots" | "--mail")
                        && !self.link.preview
                    {
                        let board = matches!(self.page, Page::Board(_));
                        if button(
                            ui,
                            if board { "Full desktop" } else { "Board UI" },
                            !self.page.dirty(),
                        )
                        .clicked()
                        {
                            self.page = if board {
                                Page::full(&self.flag)
                            } else {
                                Page::Board(Default::default())
                            };
                            self.page.start(&mut self.link);
                        }
                    }
                    if !matches!(self.page, Page::Board(_)) {
                        ui.strong(&self.link.owner);
                        ui.monospace(self.link.base.trim_start_matches("https://"));
                    }
                    if self.page.dirty() {
                        ui.label("• Unsaved");
                    }
                    if busy {
                        ui.spinner();
                    }
                });
                self.page.ui(ui, &mut self.link);
            });
        });
        if self.link.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
}
