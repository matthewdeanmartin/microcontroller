//! Native read-only HouseMetrics application. No manager session or write token.
use super::*;
use serde::Deserialize;
use std::{
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};
use thumbos::transport::Result;

#[path = "metrics/cells.rs"]
mod cells;
#[path = "metrics/chart.rs"]
mod chart;
#[cfg(test)]
#[path = "metrics/tests.rs"]
mod tests;

const PERIOD: Duration = Duration::from_secs(15);
const WINDOWS: [(&str, u64); 5] = [
    ("5 min", 5),
    ("15 min", 15),
    ("1 hour", 60),
    ("6 hours", 360),
    ("24 hours", 1440),
];
const CA: &str = "../miniframework/apps/housemetrics/certs/household-ca.crt";
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn clock(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        ms / 3600000 % 24,
        ms / 60000 % 60,
        ms / 1000 % 60
    )
}
fn age(t: u64) -> String {
    let seconds = now().saturating_sub(t) / 1000;
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        _ => format!("{}h", seconds / 3600),
    }
}
fn stale(t: u64) -> bool {
    now().abs_diff(t) > 90_000
}

#[derive(Deserialize, Default, Clone)]
struct Metric {
    id: u32,
    key: String,
    measurement: String,
    tags: String,
    field: String,
    last_t: u64,
    last_v: f64,
}
impl Metric {
    fn source(&self) -> &str {
        for tag in ["host", "source", "app", "room"] {
            if let Some((_, v)) = self
                .tags
                .split(',')
                .filter_map(|s| s.split_once('='))
                .find(|(k, _)| *k == tag)
            {
                return v;
            }
        }
        &self.measurement
    }
    fn label(&self) -> String {
        match self.field.as_str() {
            "heap_internal_free" => "Free internal RAM".into(),
            "heap_internal_min" => "Min. internal RAM".into(),
            "heap_internal_largest" => "Largest RAM block".into(),
            "heap_psram_free" => "Free PSRAM".into(),
            "heap_psram_min" => "Min. PSRAM".into(),
            "heap_psram_largest" => "Largest PSRAM block".into(),
            "uptime_s" => "Uptime".into(),
            "temp_c" if self.measurement == "board" => "Chip temperature".into(),
            "rssi" => "Wi-Fi signal".into(),
            "handshake_ms_last" => "Last handshake".into(),
            "tls_handshakes" => "TLS handshakes".into(),
            "tls_open" => "TLS connections".into(),
            "http_open" => "HTTP connections".into(),
            "wifi_disconnects" => "Wi-Fi disconnects".into(),
            "kib_out" => "Data sent".into(),
            "value" => self.measurement.replace('_', " "),
            field => {
                let mut s = field.replace('_', " ");
                if let Some(c) = s.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                s
            }
        }
    }
    fn format(&self, n: f64) -> String {
        match self.field.as_str() {
            "temp_c" => format!("{n:.1} °C"),
            "rssi" => format!("{n:.0} dBm"),
            "uptime_s" => format!("{n:.0} s"),
            "handshake_ms_last" => format!("{n:.0} ms"),
            "kib_out" => format!("{n:.0} KiB"),
            k if k.starts_with("heap_") => format!("{:.2} KiB", n / 1024.),
            _ => format!("{n:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .into(),
        }
    }
}
#[derive(Deserialize, Default)]
struct Catalog {
    series: Vec<Metric>,
}
#[derive(Deserialize)]
struct Query {
    series: Vec<Trace>,
}
#[derive(Deserialize, Default)]
struct Trace {
    key: String,
    from: u64,
    to: u64,
    #[serde(default)]
    points: Vec<Sample>,
    #[serde(default)]
    buckets: Vec<Bucket>,
    #[serde(default)]
    step: u64,
}
#[derive(Deserialize, Copy, Clone)]
struct Sample {
    t: u64,
    v: f64,
}
#[derive(Deserialize, Copy, Clone)]
struct Bucket {
    t: u64,
    min: f64,
    max: f64,
    avg: f64,
    n: u32,
}
impl Trace {
    fn readings(&self) -> Vec<Bucket> {
        if self.step > 0 {
            self.buckets.clone()
        } else {
            self.points
                .iter()
                .map(|p| Bucket {
                    t: p.t,
                    avg: p.v,
                    min: p.v,
                    max: p.v,
                    n: 1,
                })
                .collect()
        }
    }
}
#[derive(Clone, Default, PartialEq)]
struct Selection {
    key: String,
    range: usize,
}
#[derive(Default)]
struct History {
    samples: Vec<Bucket>,
    from: u64,
    to: u64,
    step: u64,
}
impl History {
    fn bounds(&self) -> (f64, f64) {
        if self.samples.is_empty() {
            return (0., 1.);
        }
        self.samples
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v.min), b.max(v.max))
            })
    }
    fn scale(&self) -> (f64, f64) {
        let (lo, hi) = self.bounds();
        let pad = ((hi - lo) * 0.12).max(if hi == lo { 1. } else { f64::EPSILON });
        (lo - pad, hi + pad)
    }
    fn fraction(&self, t: u64) -> f32 {
        (t.saturating_sub(self.from) as f64 / self.to.saturating_sub(self.from).max(1) as f64)
            .clamp(0., 1.) as f32
    }
}
struct Snapshot {
    catalog: Arc<Catalog>,
    selected: Selection,
    history: History,
    elapsed: Duration,
    received: u64,
}
struct Request {
    want: Selection,
    cached: Option<Arc<Catalog>>,
}
struct Answer {
    requested: Selection,
    result: Result<Snapshot>,
}

fn fetch(client: &reqwest::blocking::Client, base: &str, req: Request) -> Result<Snapshot> {
    let start = Instant::now();
    let catalog = match req.cached {
        Some(c) => c,
        None => Arc::new(
            client
                .get(format!("{base}/api/v1/series"))
                .send()?
                .error_for_status()?
                .json::<Catalog>()?,
        ),
    };
    let metric = catalog
        .series
        .iter()
        .find(|m| m.key == req.want.key)
        .or_else(|| {
            catalog
                .series
                .iter()
                .find(|m| m.source() == "housemetrics.local" && m.field == "temp_c")
        })
        .or_else(|| catalog.series.first());
    let mut selected = req.want;
    let mut history = History::default();
    if let Some(m) = metric {
        let end = now();
        let begin = end.saturating_sub(WINDOWS[selected.range].1 * 60_000);
        let query = client
            .get(format!("{base}/api/v1/query"))
            .query(&[
                ("ids", u64::from(m.id)),
                ("from", begin),
                ("to", end),
                ("max", 180),
            ])
            .send()?
            .error_for_status()?
            .json::<Query>()?;
        let trace = query.series.first().ok_or("Missing time series")?;
        if trace.key != m.key || trace.to <= trace.from {
            return Err("Series changed. Refreshing the catalog.".into());
        }
        history = History {
            samples: trace.readings(),
            from: trace.from,
            to: trace.to,
            step: trace.step,
        };
        selected.key = m.key.clone();
    } else {
        selected.key.clear();
    }
    Ok(Snapshot {
        catalog,
        selected,
        history,
        elapsed: start.elapsed(),
        received: now(),
    })
}

struct Monitor {
    origin: String,
    tx: Sender<Request>,
    rx: Receiver<Answer>,
    page: Option<Snapshot>,
    want: Selection,
    err: Option<String>,
    next: Instant,
    busy: bool,
    paused: bool,
    era: Era,
    dos: dos::State,
}
impl Monitor {
    fn new(ctx: &Context) -> Self {
        let hint = fusuma::ip(ctx);
        let origin = fusuma::origin(ctx)
            .or_else(|| std::env::var("SHOJI_METRICS").ok())
            .unwrap_or_else(|| "https://housemetrics.local".into())
            .trim_end_matches('/')
            .to_string();
        let base = origin.clone();
        let (tx, tasks) = mpsc::channel::<Request>();
        let (out, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let mut client = None;
            for task in tasks {
                let requested = task.want.clone();
                let result = (|| {
                    if client.is_none() {
                        client = Some(remote::routed_client(
                            hint.clone(),
                            &base,
                            "SHOJI_HM_IP",
                            CA,
                        )?);
                    }
                    fetch(client.as_ref().unwrap(), &base, task)
                })();
                if result.is_err() {
                    client = None;
                }
                if out.send(Answer { requested, result }).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        let era = Era::load();
        era.apply(ctx);
        let mut app = Self {
            origin,
            tx,
            rx,
            page: None,
            want: Default::default(),
            err: None,
            next: Instant::now(),
            busy: false,
            paused: false,
            era,
            dos: Default::default(),
        };
        app.refresh(false);
        app
    }
    fn refresh(&mut self, cached: bool) {
        if self.busy {
            return;
        }
        let catalog = self
            .page
            .as_ref()
            .filter(|_| cached)
            .map(|p| p.catalog.clone());
        self.busy = self
            .tx
            .send(Request {
                want: self.want.clone(),
                cached: catalog,
            })
            .is_ok();
    }
    fn receive(&mut self) {
        if let Ok(answer) = self.rx.try_recv() {
            self.busy = false;
            if answer.requested != self.want {
                self.refresh(true);
                return;
            }
            // Switching counters can reuse a catalog but must not postpone its refresh.
            if answer.result.as_ref().is_err()
                || !self.page.as_ref().is_some_and(|old| {
                    answer
                        .result
                        .as_ref()
                        .is_ok_and(|s| Arc::ptr_eq(&s.catalog, &old.catalog))
                })
            {
                self.next = Instant::now() + PERIOD;
            }
            match answer.result {
                Ok(snapshot) => {
                    self.err = None;
                    self.want = snapshot.selected.clone();
                    self.page = Some(snapshot);
                }
                Err(e) => self.err = Some(e.to_string()),
            }
        }
    }
    fn list(&self) -> &[Metric] {
        self.page.as_ref().map_or(&[], |p| &p.catalog.series)
    }
    fn selected(&self) -> Option<&Metric> {
        self.list().iter().find(|m| m.key == self.want.key)
    }
    fn history(&self) -> Option<&History> {
        self.page
            .as_ref()
            .filter(|p| p.selected == self.want)
            .map(|p| &p.history)
    }
    fn sources(&self) -> Vec<String> {
        let mut hosts = self
            .list()
            .iter()
            .map(|m| m.source().to_owned())
            .collect::<Vec<_>>();
        hosts.sort();
        hosts.dedup();
        hosts
    }
    fn metrics(&self) -> Vec<usize> {
        let Some(current) = self.selected() else {
            return vec![];
        };
        self.list()
            .iter()
            .enumerate()
            .filter(|(_, m)| m.source() == current.source())
            .map(|(i, _)| i)
            .collect()
    }
    fn select(&mut self, i: usize) {
        if let Some(m) = self.list().get(i) {
            self.want.key = m.key.clone();
            self.refresh(true);
        }
    }
    fn source(&mut self, source: &str) {
        let field = self
            .selected()
            .map(|m| m.field.as_str())
            .unwrap_or_default();
        let id = self
            .list()
            .iter()
            .position(|m| m.source() == source && m.field == field)
            .or_else(|| self.list().iter().position(|m| m.source() == source));
        if let Some(id) = id {
            self.select(id);
        }
    }
    fn step(&mut self, delta: isize) {
        let ids = self.metrics();
        if let Some(pos) = ids
            .iter()
            .position(|&i| self.list()[i].key == self.want.key)
        {
            self.select(ids[pos.saturating_add_signed(delta).min(ids.len() - 1)]);
        }
    }
    fn range(&mut self, i: usize) {
        self.want.range = i;
        self.refresh(true);
    }
    fn pause(&mut self) {
        self.paused = !self.paused;
        if !self.paused {
            self.refresh(false);
        }
    }
    fn state(&self) -> &'static str {
        if self.err.is_some() {
            "OFFLINE"
        } else if self.paused {
            "PAUSED"
        } else if self.page.is_none() {
            "CONNECTING"
        } else if self.selected().is_none() {
            "EMPTY"
        } else if self.selected().is_some_and(|m| stale(m.last_t)) {
            "STALE"
        } else {
            "LIVE"
        }
    }
    fn status(&self) -> String {
        if let Some(e) = &self.err {
            return format!("{}   •   Retry with F5", e);
        }
        if let Some(p) = &self.page {
            format!(
                "{}   •   {} series   •   {} UTC   •   {} ms   •   {}",
                self.origin,
                self.list().len(),
                clock(p.received),
                p.elapsed.as_millis(),
                if self.busy {
                    "Loading…"
                } else if self.paused {
                    "Paused"
                } else {
                    "15 s refresh"
                }
            )
        } else {
            format!("Connecting to {}…", self.origin)
        }
    }
    fn style(&mut self, ctx: &Context, era: Era) {
        fusuma::change_era(ctx, era);
        self.era = era;
        era.apply(ctx);
        ctx.request_repaint();
    }
    fn browser(&self, ctx: &Context) {
        ctx.open_url(OpenUrl::new_tab(&self.origin));
    }
}
impl Monitor {
    fn render(&mut self, ctx: &Context) {
        if let Some(era) = fusuma::era(ctx) {
            self.era = era;
        }
        let hidden = ctx.input(|i| i.viewport().minimized == Some(true));
        if hidden {
            return;
        }
        self.receive();
        if !self.paused && Instant::now() >= self.next {
            self.refresh(false);
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        for (key, era) in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
        ]
        .into_iter()
        .zip(Era::ALL)
        {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key)) {
                self.style(ctx, era);
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.refresh(false);
        }
        if ctx.input(|i| i.key_pressed(Key::F6)) {
            self.pause();
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.step(1);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.step(-1);
        }
        if self.era.dos() {
            self.cells(ctx)
        } else {
            self.graphical(ctx)
        }
    }
}
impl eframe::App for Monitor {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        manager::remember_position(ctx);
        self.render(ctx)
    }
}
pub(super) fn create(ctx: &Context) -> Box<dyn eframe::App> {
    let mut app = Monitor::new(ctx);
    if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
        let limit = if fusuma::embedded(ctx) { 1200 } else { 4000 };
        for _ in 0..limit {
            app.receive();
            if !app.busy {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    Box::new(app)
}
pub(super) fn launch() -> eframe::Result {
    let opts = manager::options([1100., 720.], [870., 585.]);
    eframe::run_native(
        "HouseMetrics  •  System Monitor  —  Shoji",
        opts,
        Box::new(|cc| Ok(create(&cc.egui_ctx))),
    )
}
