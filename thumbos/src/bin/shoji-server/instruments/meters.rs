use super::*;
use std::collections::{HashMap, VecDeque};
fn stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn num(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}
fn fmt(ms: u64) -> String {
    let t = ms / 1000;
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
fn temp(v: &Value) -> Option<f32> {
    v["temp_c"]
        .as_f64()
        .or(v["die_celsius"].as_f64())
        .map(|t| t as f32)
}
fn signal(v: &Value) -> Option<f32> {
    v["wifi"]["rssi"]
        .as_f64()
        .filter(|r| *r < 0.)
        .map(|r| r as f32)
}
fn read(d: &Device) -> Result<Value> {
    if d.service == "thumbos" {
        return Board::connect()?.telemetry();
    }
    let client = remote::client_at(&d.origin, d.ip.as_deref(), CA)?;
    let r = client
        .get(format!("{}/api/v1/sys", d.origin))
        .timeout(Duration::from_secs(18))
        .send()?
        .error_for_status()?;
    let data: Value = serde_json::from_reader(std::io::Read::take(r, 65536))?;
    if data["app"] != d.service
        || (!d.mac.is_empty()
            && !data["wifi"]["mac"]
                .as_str()
                .unwrap_or("")
                .eq_ignore_ascii_case(&d.mac))
    {
        return Err("Device identity changed. Check Program Manager.".into());
    }
    Ok(data)
}
#[derive(Default)]
struct History {
    latest: Value,
    at: Option<Instant>,
    samples: VecDeque<(Option<f32>, Option<f32>)>,
    boots: VecDeque<String>,
    drift: Option<i64>,
}
impl History {
    fn push(&mut self, v: Value) {
        let up = num(&v, "uptime_ms");
        let last = num(&self.latest, "uptime_ms");
        let reset = self
            .at
            .is_some_and(|at| up.saturating_add(2500) < last + at.elapsed().as_millis() as u64);
        if self.at.is_none() || reset {
            let now = time::OffsetDateTime::now_utc();
            self.boots.push_front(format!(
                "{} {:02}:{:02} UTC    {}    {}",
                now.date(),
                now.hour(),
                now.minute(),
                if reset {
                    "Restart observed"
                } else {
                    "First sample"
                },
                v["reset_reason"].as_str().unwrap_or("Unknown reset cause")
            ));
            self.boots.truncate(24);
        }
        self.samples.push_back((signal(&v), temp(&v)));
        if self.samples.len() > 120 {
            self.samples.pop_front();
        }
        let wall = num(&v, "wall_ms");
        self.drift = (wall > 0).then(|| wall as i64 - stamp() as i64);
        self.latest = v;
        self.at = Some(Instant::now());
    }
}
#[derive(Default)]
pub(super) struct Meters {
    id: String,
    history: HashMap<String, History>,
    poll: Option<Instant>,
    auto: bool,
    compare: bool,
    timer: Value,
    taken: Option<Instant>,
    seconds: u64,
    clock_mode: bool,
    hour: u64,
    minute: u64,
    timed_out: bool,
    started: bool,
    neighborhood: usize,
    directory: Option<Box<manager::Directory>>,
}
impl Meters {
    pub fn accept(&mut self, id: &str, v: Value, w: &mut Work) {
        let h = self.history.entry(id.into()).or_default();
        h.push(v);
        self.poll = Some(Instant::now());
        w.status = format!(
            "Sampled {} UTC    ·    {} readings",
            fmt(stamp() % 86400000),
            h.samples.len()
        );
    }
    pub fn failed(&mut self) {
        self.auto = false;
        self.poll = Some(Instant::now());
    }
    pub fn timer(&mut self, v: Value, w: &mut Work) {
        self.timer = v;
        self.taken = Some(Instant::now());
        self.timed_out = false;
        w.status = "Chonkster timer  ·  survives closing the app until board restart".into();
    }
    fn demo(&mut self, devices: &[Device], w: &mut Work) {
        for (i, d) in devices.iter().enumerate() {
            for n in 0..45 {
                let x = (n as f64) / 5.0 + i as f64;
                self.accept(&d.origin,json!({"temp_c":42.+i as f64*2.+x.sin()*3.+(x*4.).cos(),"uptime_ms":10000000+n*5000,"wall_ms":stamp(),"reset_reason":"Power on","wifi":{"rssi":-63.+x.sin()*6.+(x*3.).cos()*2.,"channel":6,"disconnects":2}}),w);
            }
        }
        self.timer(
            json!({"elapsed_ms":62300,"running":true,"remaining_ms":530000}),
            w,
        );
        self.compare = true;
        w.status = "Sample data • offline".into();
    }
    fn request(&mut self, d: &Device, w: &mut Work) {
        let d = d.clone();
        w.run("Reading board…", move |_| {
            let v = read(&d)?;
            Ok(Data::Telemetry(d.origin, v))
        });
    }
    fn command(&mut self, w: &mut Work, action: &'static str, n: u64) {
        w.run("Checking board timer…", move |_| {
            Ok(Data::Timer(Board::connect()?.timer(action, n)?))
        });
    }
    pub fn ui(&mut self, ui: &mut Ui, flag: &str, w: &mut Work) {
        let mut devices = fusuma::devices(ui.ctx());
        if flag == "--neighborhood" {
            if !fusuma::embedded(ui.ctx()) {
                let directory = self
                    .directory
                    .get_or_insert_with(|| Box::new(manager::Directory::new(ui.ctx())));
                devices = directory.entries();
            }
            self.network(ui, &devices, w);
            return;
        }
        let mut seen = std::collections::HashSet::new();
        devices.retain(|d| {
            d.supports(if flag == "--timer" {
                Capability::Timer
            } else {
                Capability::Telemetry
            }) && seen.insert(d.origin.clone())
        });
        if devices.is_empty() {
            ui.label("No compatible household connections. Open Program Manager.");
            return;
        }
        if !self.started {
            self.started = true;
            self.seconds = 300;
            self.hour = 12;
            if w.preview {
                self.demo(&devices, w);
            }
        }
        if flag == "--timer" {
            self.stopwatch(ui, w);
            return;
        }
        let previous = self.id.clone();
        if !devices.iter().any(|d| d.origin == self.id) {
            self.id = devices[0].origin.clone();
        }
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!w.busy(), |ui| {
                ComboBox::from_id_salt("board")
                    .selected_text(
                        devices
                            .iter()
                            .find(|d| d.origin == self.id)
                            .unwrap()
                            .label(),
                    )
                    .show_ui(ui, |ui| {
                        for d in &devices {
                            ui.selectable_value(&mut self.id, d.origin.clone(), d.label());
                        }
                    });
                refresh = click(ui, "Sample");
            });
            ui.checkbox(&mut self.auto, "Every 15 s");
            if flag == "--thermograph" {
                ui.checkbox(&mut self.compare, "Compare boards");
            }
        });
        let d = devices.iter().find(|d| d.origin == self.id).unwrap();
        if self.auto {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let due = self.auto && self.poll.is_none_or(|p| p.elapsed().as_secs() >= 15);
        if !w.busy() && (refresh || (!w.preview && (self.id != previous || due))) {
            let sample = if due && self.compare {
                devices
                    .iter()
                    .filter(|v| v.online || v.origin == self.id)
                    .max_by_key(|v| {
                        self.history
                            .get(&v.origin)
                            .and_then(|h| h.at)
                            .map_or(u64::MAX, |t| t.elapsed().as_millis() as u64)
                    })
                    .unwrap()
            } else {
                d
            };
            self.request(sample, w);
        }
        ui.separator();
        let Some(h) = self.history.get(&self.id) else {
            ui.label("No recent sample for this board.");
            return;
        };
        let v = &h.latest;
        let delta = h.at.unwrap().elapsed().as_millis() as u64;
        let up = num(v, "uptime_ms").max(num(v, "uptime_seconds") * 1000);
        match flag {
            "--clock" => {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                let wall = num(v, "wall_ms");
                let t = if wall > 0 { wall + delta } else { up + delta };
                ui.columns(2, |c| {
                    analog(&mut c[0], t);
                    let ui = &mut c[1];
                    section(
                        ui,
                        if wall > 0 {
                            "Board time   /   UTC"
                        } else {
                            "Uptime   /   clock unset"
                        },
                    );
                    ui.label(
                        RichText::new(fmt(if wall > 0 { t % 86400000 } else { t }))
                            .monospace()
                            .size(36.),
                    );
                    if let Some(diff) = h.drift {
                        ui.label(format!("Offset vs desktop at sample    {diff:+} ms"));
                        ui.small("Includes network latency.");
                    }
                    ui.label(format!("Uptime   {}", fmt(up)));
                    if d.supports(Capability::Timer)
                        && button(ui, "Set clock from PC", !w.busy() && !w.preview).clicked()
                    {
                        let key = d.origin.clone();
                        w.run("Setting boot-relative clock…", move |_| {
                            let b = Board::connect()?;
                            b.timer("sync", stamp() / 1000)?;
                            Ok(Data::Telemetry(key, b.telemetry()?))
                        });
                    }
                    if d.supports(Capability::Timer) {
                        ui.small("Chonkster keeps this clock until reboot.");
                    }
                });
            }
            "--power" => {
                section(ui, "Power and reset history");
                ui.heading(format!("Uptime    {}", fmt(up)));
                let reason = v["reset_reason"].as_str().unwrap_or("Not reported");
                if reason.to_lowercase().contains("brown") {
                    ui.colored_label(RED, "Brownout reported by the board.");
                }
                ui.label(format!("Last reset    {reason}"));
                ui.label(format!(
                    "Wi-Fi disconnects    {}",
                    num(&v["wifi"], "disconnects")
                ));
                ui.small("Observed this session. A restart can only be detected between samples. No voltage or current sensor is assumed.");
                ui.separator();
                ScrollArea::vertical().show(ui, |ui| {
                    for s in &h.boots {
                        ui.monospace(s);
                    }
                });
            }
            "--signal" => {
                if let Some(db) = signal(v) {
                    ui.heading(format!(
                        "{db:.0} dBm    ·    {}    ·    Channel {}",
                        if db >= -60. {
                            "Strong"
                        } else if db >= -72. {
                            "Fair"
                        } else {
                            "Weak"
                        },
                        num(&v["wifi"], "channel")
                    ));
                    ui.label(format!("{} disconnects since boot   •   Signal strength alone does not measure throughput.",num(&v["wifi"],"disconnects")));
                    plot(
                        ui,
                        vec![(NAVY, h.samples.iter().map(|s| s.0).collect())],
                        -100.,
                        -30.,
                    );
                } else {
                    ui.label(
                        "No station RSSI reported. Check the firmware or direct access point mode.",
                    );
                }
            }
            _ => {
                let mut series = vec![];
                let mut low = 1000f32;
                let mut high = -1000f32;
                ui.horizontal_wrapped(|ui| {
                    for d in &devices {
                        if !self.compare && d.origin != self.id {
                            continue;
                        }
                        let Some(h) = self.history.get(&d.origin) else {
                            continue;
                        };
                        let Some(t) = temp(&h.latest) else { continue };
                        let color = [
                            NAVY,
                            GREEN,
                            RED,
                            Color32::from_rgb(112, 39, 136),
                            TEAL,
                            Color32::from_rgb(154, 88, 22),
                        ][series.len() % 6];
                        let values = h.samples.iter().map(|s| s.1).collect::<Vec<_>>();
                        let mut count = 0;
                        let mut total = 0.;
                        for sample in values.iter().flatten() {
                            low = low.min(*sample);
                            high = high.max(*sample);
                            total += sample;
                            count += 1;
                        }
                        let anomaly = count > 4 && (t - total / count as f32).abs() > 5.;
                        ui.colored_label(
                            color,
                            format!(
                                "{}  {t:.1} °C{}",
                                d.label(),
                                if anomaly { "  ! change >5°C" } else { "" }
                            ),
                        );
                        series.push((color, values));
                    }
                });
                if series.is_empty() {
                    ui.label("No chip temperature sensor reported.");
                } else {
                    ui.small("Chip temperatures • last 120 samples per board. Compare rotates one board per interval.");
                    plot(ui, series, low.floor() - 1., high.ceil() + 1.);
                }
            }
        }
    }
    fn network(&mut self, ui: &mut Ui, devices: &[Device], w: &mut Work) {
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Discover", !w.preview).clicked() {
                if let Some(dir) = &mut self.directory {
                    dir.discover(ui.ctx());
                } else {
                    fusuma::discover(ui.ctx());
                }
            }
            if fusuma::embedded(ui.ctx()) && click(ui, "Program Manager") {
                fusuma::shortcut(ui.ctx(), "--manager");
            }
            ui.label(format!(
                "{} of {} applications online",
                devices.iter().filter(|d| d.online).count(),
                devices.len()
            ));
        });
        if devices.is_empty() {
            return;
        }
        self.neighborhood = self.neighborhood.min(devices.len() - 1);
        ui.columns(2, |cols| {
            ScrollArea::vertical()
                .id_salt("hosts")
                .show(&mut cols[0], |ui| {
                    for (i, d) in devices.iter().enumerate() {
                        if row(
                            ui,
                            &d.app,
                            d.label(),
                            i == self.neighborhood,
                            if d.online { GREEN } else { Color32::GRAY },
                            Some("fleet"),
                        )
                        .clicked()
                        {
                            self.neighborhood = i;
                        }
                    }
                });
            let d = &devices[self.neighborhood];
            let ui = &mut cols[1];
            section(ui, &d.app);
            ui.monospace(d.label());
            ui.label(&d.status);
            ui.label(format!("Board   {}", d.mac));
            if let Some(ip) = &d.ip {
                ui.label(format!("Address   {ip}"));
            }
            if button(ui, "Launch", d.online && !w.preview).clicked() {
                if let Some(dir) = &mut self.directory {
                    dir.open(&d.id);
                } else if !fusuma::open_device(ui.ctx(), &d.id) {
                    w.status = "Connection changed. Refresh Program Manager.".into();
                }
            }
            if d.supports(Capability::Files) {
                ui.label("Files   •   Board timer   •   Telemetry");
            } else {
                ui.label("Household HTTPS   •   Telemetry");
            }
        });
    }
    fn stopwatch(&mut self, ui: &mut Ui, w: &mut Work) {
        let idle = !w.busy() && !w.preview;
        if self.taken.is_none() && self.poll.is_none() && idle {
            self.command(w, "status", 0);
        }
        ui.horizontal(|ui| {
            ui.strong("Chonkster   /   Board timer");
            if button(ui, "Refresh", idle).clicked() {
                self.command(w, "status", 0);
            }
        });
        let Some(t) = self.taken else {
            ui.label("Requires the timer firmware and a flash grant.");
            return;
        };
        let delta = t.elapsed().as_millis() as u64;
        let running = self.timer["running"] == true;
        let elapsed = num(&self.timer, "elapsed_ms") + if running { delta } else { 0 };
        let left = self.timer["remaining_ms"]
            .as_u64()
            .map(|v| v.saturating_sub(delta));
        if running || left.is_some_and(|l| l > 0) {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            section(ui, "Stopwatch");
            ui.label(
                RichText::new(format!("{}.{:01}", fmt(elapsed), elapsed / 100 % 10))
                    .monospace()
                    .size(32.),
            );
            ui.horizontal(|ui| {
                if button(ui, if running { "Pause" } else { "Start" }, idle).clicked() {
                    self.command(w, if running { "pause" } else { "start" }, 0);
                }
                if button(ui, "Reset", idle).clicked() {
                    self.command(w, "reset", 0);
                }
            });
            ui.label("Time is held in board RAM. Refresh to check for a reboot.");
            let ui = &mut cols[1];
            section(ui, "Alarm");
            if let Some(left) = left {
                if left == 0 {
                    ui.colored_label(RED, RichText::new("TIME’S UP").size(26.));
                    if !self.timed_out {
                        w.status = "Alarm elapsed on Chonkster.".into();
                        self.timed_out = true;
                    }
                } else {
                    ui.heading(fmt(left + 999));
                }
                if button(ui, "Clear", idle).clicked() {
                    self.command(w, "clear", 0);
                }
            } else {
                ui.checkbox(&mut self.clock_mode, "At a time of day (UTC)");
                if self.clock_mode {
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(&mut self.hour).range(0..=23).suffix(" h"));
                        ui.add(
                            DragValue::new(&mut self.minute)
                                .range(0..=59)
                                .suffix(" min"),
                        );
                    });
                } else {
                    ui.add(
                        DragValue::new(&mut self.seconds)
                            .range(1..=604800)
                            .suffix(" seconds"),
                    );
                }
                if button(ui, "Set alarm", idle).clicked() {
                    let n = if self.clock_mode {
                        (86400 + self.hour * 3600 + self.minute * 60 - stamp() / 1000 % 86400 - 1)
                            % 86400
                            + 1
                    } else {
                        self.seconds
                    };
                    self.command(w, "arm", n);
                }
            }
            ui.small("Visual alert in this window. Reopen it to see an elapsed alarm.");
        });
    }
}
fn analog(ui: &mut Ui, ms: u64) {
    let size = ui.available_width().min(ui.available_height()).min(300.);
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    let radius = size * 0.46;
    p.circle(c, radius, WHITE, Stroke::new(3_f32, NAVY));
    let angle = |t: f32| Vec2::angled((t - 0.25) * std::f32::consts::TAU) * radius;
    for i in 0..60 {
        let a = angle(i as f32 / 60.);
        p.line_segment(
            [c + a * 0.96, c + a * if i % 5 == 0 { 0.84 } else { 0.92 }],
            Stroke::new(1.5_f32, BLACK),
        );
    }
    for (period, len, width, col) in [
        (43200000, 0.54, 5_f32, NAVY),
        (3600000, 0.76, 3., BLACK),
        (60000, 0.8, 1.5, RED),
    ] {
        p.line_segment(
            [c, c + angle((ms % period) as f32 / period as f32) * len],
            Stroke::new(width, col),
        );
    }
    p.circle_filled(c, 4., NAVY);
}
fn plot(ui: &mut Ui, series: Vec<(Color32, Vec<Option<f32>>)>, low: f32, high: f32) {
    let (r, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 0., WHITE);
    bevel(p, r, true);
    let b = r.shrink2(vec2(12., 14.)).with_min_x(r.left() + 52.);
    for i in 0..=4 {
        let f = i as f32 / 4.;
        let y = b.bottom() - b.height() * f;
        p.line_segment(
            [pos2(b.left(), y), pos2(b.right(), y)],
            Stroke::new(1_f32, Color32::LIGHT_GRAY),
        );
        p.text(
            pos2(b.left() - 5., y),
            Align2::RIGHT_CENTER,
            format!("{:.1}", low + (high - low) * f),
            FontId::monospace(12.),
            BLACK,
        );
    }
    for (color, samples) in series {
        let mut last = None;
        for (i, v) in samples.iter().enumerate() {
            let Some(v) = v else {
                last = None;
                continue;
            };
            let x = b.right()
                - b.width() * (samples.len() - 1 - i) as f32 / (samples.len() - 1).max(12) as f32;
            let pt = pos2(
                x,
                b.bottom() - b.height() * ((*v - low) / (high - low)).clamp(0., 1.),
            );
            if let Some(prev) = last {
                p.line_segment([prev, pt], Stroke::new(2_f32, color));
            }
            p.circle_filled(pt, 2.5, color);
            last = Some(pt);
        }
    }
}
#[test]
fn restart_and_missing_measurements() {
    let mut h = History::default();
    h.push(json!({"uptime_ms":50000}));
    h.push(json!({"uptime_ms":3,"reset_reason":"Brownout"}));
    assert_eq!(h.boots.len(), 2);
    assert!(h.boots[0].contains("Brownout"));
    assert_eq!(h.samples[1], (None, None));
}
