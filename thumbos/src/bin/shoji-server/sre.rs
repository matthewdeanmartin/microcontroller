//! Native, read-only view of the most recent SRE bot observations.
use super::*;
use admin::*;
#[path = "sre/api.rs"]
mod api;
use api::*;

fn stamp(ms: u64) -> String {
    let Ok(t) = time::OffsetDateTime::from_unix_timestamp_nanos(ms as i128 * 1_000_000) else {
        return "unknown".into();
    };
    format!("{} {:02}:{:02} UTC", t.date(), t.hour(), t.minute())
}
fn now() -> String {
    stamp(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    )
}
fn health(s: &str) -> (&str, Color32) {
    match s {
        "ok" | "o" => ("Healthy", GREEN),
        "warn" | "w" => ("Warning", Color32::from_rgb(152, 86, 0)),
        "fail" | "f" => ("Failed", RED),
        "down" | "d" => ("Unreachable", RED),
        "none" | "n" => ("No health endpoint", BLACK),
        "" | "-" | "?" => ("Unobserved", Color32::DARK_GRAY),
        other => (other, BLACK),
    }
}
fn fleet(ui: &mut Ui, report: &Overview, selected: &mut String) {
    if report.boards.is_empty() {
        ui.label("No targets configured in SRE.");
        return;
    }
    if !report.boards.iter().any(|b| &b.host == selected) {
        selected.clone_from(&report.boards[0].host);
    }
    ui.columns(2, |cols| {
        section(
            &mut cols[0],
            format!(
                "{} boards   /   {} findings",
                report.boards.len(),
                report.findings.len()
            ),
        );
        for board in &report.boards {
            let (text, color) = health(board.status.as_deref().unwrap_or(""));
            if row(
                &mut cols[0],
                &board.host,
                text,
                board.host == *selected,
                color,
                None,
            )
            .clicked()
            {
                selected.clone_from(&board.host);
            }
        }
        let ui = &mut cols[1];
        let b = report.boards.iter().find(|b| b.host == *selected).unwrap();
        section(ui, &b.host);
        field(
            ui,
            "Last boot",
            b.boot_ms.map(stamp).unwrap_or_else(|| "Unknown".into()),
        );
        field(ui, "Readings", b.readings.to_string());
        section(ui, "Last reading   /   usual");
        let value = |v: Option<i64>| v.map_or_else(|| "—".into(), |n| n.to_string());
        for (label, a, c) in [
            ("Free heap · KiB", b.heap_kib, b.heap_usual_kib),
            ("Largest · KiB", b.largest_kib, b.largest_usual_kib),
            ("Wi-Fi · dBm", b.rssi, b.rssi_usual),
        ] {
            field(ui, label, format!("{}   /   {}", value(a), value(c)));
        }
        section(ui, "Reset history");
        let resets = b.resets.as_deref().unwrap_or_default();
        if resets.is_empty() {
            ui.label("No recorded resets");
        }
        for r in resets {
            ui.label(format!("{}    {}", stamp(r.at_ms), r.kind));
        }
    });
}
fn history(ui: &mut Ui, h: &History) {
    section(ui, "Seven-day health history · UTC");
    if h.days.is_empty() {
        ui.label("No daily observations yet.");
    } else {
        Grid::new("history")
            .striped(true)
            .spacing([14., 8.])
            .show(ui, |ui| {
                ui.strong("Board");
                for d in &h.days {
                    ui.strong(stamp(d.at_ms).get(5..10).unwrap_or("?"));
                }
                ui.end_row();
                for (i, host) in h.hosts.iter().enumerate() {
                    ui.label(host);
                    for d in &h.days {
                        let s = d.statuses.chars().nth(i).unwrap_or('?').to_string();
                        let (name, c) = health(&s);
                        ui.colored_label(
                            c,
                            match s.as_str() {
                                "n" => "N/A",
                                "o" => "OK",
                                "w" => "Warn",
                                "d" => "Down",
                                "f" => "Fail",
                                _ => "—",
                            },
                        )
                        .on_hover_text(name);
                    }
                    ui.end_row();
                }
            });
    }
    section(ui, "Recent changes");
    for e in &h.events {
        ui.strong(format!(
            "{}   {}   {}   {}",
            stamp(e.at_ms),
            e.host,
            e.check,
            e.status
        ));
        ui.label(&e.detail);
        if let Some(t) = e.last_ok_ms {
            ui.small(format!("Previous success   {}", stamp(t)));
        }
    }
}
struct Console {
    base: String,
    password: String,
    tab: usize,
    selected: String,
    tx: Sender<Request>,
    rx: Receiver<Answer>,
    busy: bool,
    signed_in: bool,
    report: Option<Report>,
    issues: Option<Issues>,
    status: String,
    fetched: String,
}
impl Console {
    fn request(&mut self, request: Request) {
        if self.busy {
            return;
        }
        self.status = "Contacting service…".into();
        self.busy = self.tx.send(request).is_ok();
        if !self.busy {
            self.status = "Worker stopped. Reopen this window.".into();
        }
    }
    fn receive(&mut self) {
        while let Ok(answer) = self.rx.try_recv() {
            self.busy = false;
            match answer {
                Answer::SignedOut(reason) => {
                    self.report = None;
                    self.issues = None;
                    self.signed_in = false;
                    self.selected.clear();
                    self.fetched.clear();
                    self.tab = 0;
                    self.status = reason;
                }
                Answer::Error(reason) => {
                    self.signed_in = true;
                    self.status = reason;
                }
                Answer::Data(report) => {
                    self.signed_in = true;
                    self.fetched = now();
                    self.status = "Read only    •    Observations from the last bot run".into();
                    self.report = Some(*report);
                }
                Answer::Issues(issues) => {
                    self.status = format!("Tracker refreshed   {}", now());
                    self.issues = Some(issues);
                }
            }
        }
    }
    fn sign_in(&mut self, ui: &mut Ui) {
        let size = vec2(450., 262.);
        let r = Rect::from_center_size(ui.available_rect_before_wrap().center(), size);
        bevel(ui.painter(), r, false);
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink(18.)), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26., 23.), Sense::hover());
                icon(ui, r.min, "fleet");
                ui.label(RichText::new("Sign in to SRE").size(20.).color(NAVY));
            });
            ui.separator();
            ui.label(&self.base);
            ui.label("Operator password");
            let edit = ui.add_enabled(
                !self.busy,
                TextEdit::singleline(&mut self.password)
                    .password(true)
                    .desired_width(f32::INFINITY),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if !self.busy && ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            ui.add_space(6.);
            let ready = !self.busy && !self.password.is_empty();
            if (button(ui, "Sign in", ready).clicked() || enter) && ready {
                let pass = std::mem::take(&mut self.password);
                self.request(Request::Login(pass));
            }
            ui.small("This window keeps the session in memory only.");
        });
    }
    fn body(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (n, name) in ["Fleet", "Findings", "History", "Pending", "Issues"]
                .iter()
                .enumerate()
            {
                if button(ui, name, self.tab != n).clicked() {
                    self.tab = n;
                }
            }
            if button(ui, "Refresh", !self.busy).clicked() {
                self.request(if self.tab == 4 {
                    Request::Tracker
                } else {
                    Request::Refresh
                });
            }
            if button(ui, "Sign out", !self.busy).clicked() {
                self.report = None;
                self.issues = None;
                self.request(Request::Logout);
            }
            ui.hyperlink_to("Web console", format!("{}/app/sre", self.base));
        });
        ui.small(format!(
            "{}     •     Bot snapshot retrieved   {}",
            self.base, self.fetched
        ));
        paper(ui, |ui| {
            if self.tab == 4 {
                section(ui, "Open SRE issues");
                ui.hyperlink_to("Open issue tracker", "https://ops.local/issues");
                if let Some(data) = &self.issues {
                    ui.label(format!("Showing {} of {}", data.issues.len(), data.total));
                    for issue in &data.issues {
                        ui.hyperlink_to(
                            format!("#{}   {}", issue.id, issue.title),
                            format!("https://ops.local/issues/{}", issue.id),
                        );
                        ui.small(format!(
                            "{}     •     {} occurrences",
                            issue.priority, issue.count
                        ));
                    }
                } else if button(ui, "Load from tracker", !self.busy).clicked() {
                    self.request(Request::Tracker);
                }
                return;
            }
            let Some(report) = &self.report else {
                ui.label("No snapshot available. Use Refresh to retry.");
                return;
            };
            match self.tab {
                0 => fleet(ui, &report.overview, &mut self.selected),
                1 => {
                    section(ui, "Active findings");
                    if report.overview.findings.is_empty() {
                        ui.label("No active findings");
                    }
                    for f in &report.overview.findings {
                        ui.strong(format!("{}   /   {}   /   {}", f.host, f.rule, f.action));
                        ui.label(&f.todo);
                        ui.small(format!("Since {}", stamp(f.since_ms)));
                    }
                    section(ui, "Observations");
                    for line in &report.overview.observations {
                        ui.label(line);
                    }
                }
                2 => history(ui, &report.history),
                _ => {
                    section(ui, "Pending action");
                    if let Some(p) = &report.actions.pending {
                        field(ui, "Board", &p.board);
                        field(ui, "Action", &p.action);
                        field(ui, "Stage", &p.stage);
                        field(ui, "Earliest start", stamp(p.not_before_ms));
                        field(ui, "Expires", stamp(p.expires_ms));
                        ui.strong(&p.summary);
                        ui.label(&p.evidence);
                        ui.label("Use the web console for approvals and cancellations.");
                    } else {
                        ui.label("No action pending.");
                    }
                }
            }
        });
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        if (self.signed_in || self.busy) && self.tx.send(Request::Logout).is_ok() {
            let end = Instant::now() + Duration::from_secs(5);
            while let Ok(reply) = self
                .rx
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                if matches!(reply, Answer::SignedOut(_)) {
                    break;
                }
            }
        }
    }
}
impl eframe::App for Console {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        manager::remember_position(ctx);
        self.receive();
        let status = self.status.clone();
        console(ctx, "SRE Monitor    •    Mastomini Bots", &status, |ui| {
            if self.signed_in {
                self.body(ui);
            } else {
                self.sign_in(ui);
            }
        });
    }
}
pub(super) fn launch() -> eframe::Result {
    let base = std::env::var("SHOJI_SRE")
        .unwrap_or_else(|_| "https://mastomini-bots.local".into())
        .trim_end_matches('/')
        .to_string();
    eframe::run_native(
        "SRE Monitor  —  Shoji",
        manager::options([930., 620.], [815., 490.]),
        Box::new(move |cc| Ok(create(&cc.egui_ctx, base))),
    )
}
pub(super) fn create(ctx: &Context, base: String) -> Box<dyn eframe::App> {
    setup(ctx);
    let (tx, rx) = start(ctx.clone(), base.clone());
    Box::new(Console {
        base,
        password: String::new(),
        tab: 0,
        selected: String::new(),
        tx,
        rx,
        busy: false,
        signed_in: false,
        report: None,
        issues: None,
        status: "Ready    •    Sign in to view the household fleet".into(),
        fetched: String::new(),
    })
}
