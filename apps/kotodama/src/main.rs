mod auth;
mod queue;
mod shoji;
mod voice;

use chrono::{Local, Timelike};
use miniframework::{
    desktop::{self, DesktopPlatform, Https},
    sys::{Platform, SysInfo},
    Config, Reply, Request, Service, Site,
};
use queue::{Queue, Settings, SOURCES};
use serde_json::{json, Value};
use std::{
    fs, io,
    net::Ipv4Addr,
    sync::{Arc, Condvar, Mutex},
    thread,
};

struct Identity(String);
impl Platform for Identity {
    fn sysinfo(&self) -> SysInfo {
        let mut info = DesktopPlatform.sysinfo();
        info.wifi.mac = self.0.clone();
        info
    }
}

struct Shared {
    auth: Mutex<auth::Auth>,
    q: Mutex<Queue>,
    work: Condvar,
}
#[derive(Clone)]
struct App(Arc<Shared>);
const SETTINGS: &str = ".local/mixer.json";
fn save(settings: &Settings) -> io::Result<()> {
    fs::write(".local/mixer.tmp", serde_json::to_vec_pretty(settings)?)?;
    fs::rename(".local/mixer.tmp", SETTINGS)
}
type Response = Result<Value, (u16, &'static str)>;
fn bad(m: &'static str) -> (u16, &'static str) {
    (400, m)
}
fn field<'a>(body: &'a Value, name: &str) -> &'a str {
    body[name].as_str().unwrap_or_default()
}
fn id(b: &Value) -> u64 {
    b["id"]
        .as_u64()
        .or_else(|| field(b, "id").parse().ok())
        .unwrap_or(0)
}

impl App {
    fn api(&self, r: &Request<'_>, out: &mut Reply<'_>) -> Response {
        let cookie = r.header("Cookie");
        let mut auth = self.0.auth.lock().unwrap();
        let who = auth.identity(r.header("Authorization"), cookie);
        let admin = matches!(who.as_deref(), Some("owner" | "panel"));
        let mut q = self.0.q.lock().unwrap();
        let hour = Local::now().hour();
        if r.method == "GET" && r.path == "/api/v1/shoji" {
            return Ok(shoji::screen(
                &q,
                admin,
                &r.param("page").unwrap_or_default(),
                r.param("id").and_then(|s| s.parse().ok()).unwrap_or(0),
            ));
        }
        if r.method == "GET" && r.path == "/api/v1/state" && admin {
            return Ok(
                json!({"settings":q.settings,"voices":q.names,"history":q.history,"quiet":q.settings.quiet(hour),"profiles":SOURCES}),
            );
        }
        if r.method != "POST" {
            return Err((401, "Pair this client."));
        }
        if r.header("Content-Type").split(';').next() != Some("application/json") {
            return Err((415, "Use JSON."));
        }
        let b: Value = serde_json::from_slice(&r.body_bytes().map_err(|_| bad("Body too large."))?)
            .map_err(|_| bad("Expected JSON."))?;
        if !b.is_object() {
            return Err(bad("Expected an object."));
        }
        if r.path == "/api/v1/login" {
            let key = auth
                .login(field(&b, "code"))
                .ok_or((403, "Invalid or expired code."))?;
            out.header(
                "Set-Cookie",
                format!(
                    "__Host-koto={key}; Secure; Path=/; HttpOnly; SameSite=Strict; Max-Age=43200"
                ),
            );
            return Ok(json!({"paired":true}));
        }
        let who = who.as_deref().ok_or((401, "Pair this client."))?;
        if !admin && r.path != "/api/v1/speak" {
            return Err((403, "Announcement key only."));
        }
        match r.path {
            "/api/v1/pair" if who == "owner" => return Ok(json!({"code":auth.issue()})),
            "/api/v1/logout" => {
                auth.logout(cookie);
                out.header(
                    "Set-Cookie",
                    "__Host-koto=; Secure; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
                );
            }
            "/api/v1/mute" | "/api/v1/unmute" | "/api/v1/settings" => {
                let mut updated = q.settings.clone();
                if r.path == "/api/v1/settings" {
                    for (k, v) in b.as_object().unwrap() {
                        match k.as_str() {
                            "volume" => {
                                updated.volume = v
                                    .as_i64()
                                    .and_then(|n| i32::try_from(n).ok())
                                    .ok_or(bad("Invalid volume."))?
                            }
                            "from" | "until" => {
                                let h =
                                    v.as_u64().filter(|n| *n < 24).ok_or(bad("Invalid hour."))?
                                        as u32;
                                if k == "from" {
                                    updated.from = h
                                } else {
                                    updated.until = h
                                }
                            }
                            "room" => updated.room = field(&b, k).trim().to_string(),
                            key if SOURCES.contains(&key) => {
                                updated.voices.insert(k.clone(), field(&b, k).into());
                            }
                            _ => return Err(bad("Unknown setting.")),
                        }
                    }
                } else {
                    updated.muted = r.path == "/api/v1/mute"
                }
                if !updated.validate(&q.names) {
                    return Err(bad("Check the room, voices and volume."));
                }
                save(&updated).map_err(|_| (500, "Could not save mixer."))?;
                if updated.muted || (!q.settings.quiet(hour) && updated.quiet(hour)) {
                    q.stop()
                }
                q.settings = updated;
            }
            "/api/v1/stop" => q.stop(),
            "/api/v1/speak" | "/api/v1/preview" | "/api/v1/replay" => {
                if let Some(room) = b.get("room") {
                    if room.as_str() != Some(q.settings.room.as_str()) {
                        return Err((409, "Wrong room."));
                    }
                }
                let (source, text, priority) = if r.path == "/api/v1/replay" {
                    let l = q
                        .history
                        .iter()
                        .find(|l| l.id == id(&b))
                        .ok_or((404, "History item expired."))?;
                    (l.source.clone(), l.text.clone(), false)
                } else {
                    let source = if admin {
                        b["source"].as_str().unwrap_or("Desk")
                    } else {
                        who
                    };
                    (
                        source.to_owned(),
                        field(&b, "text").to_owned(),
                        (admin || who == "SRE") && b["priority"] == true,
                    )
                };
                let line = q
                    .submit(&source, &text, priority, r.path == "/api/v1/preview", hour)
                    .map_err(|m| {
                        if m.starts_with("Queue") {
                            (429, m)
                        } else {
                            bad(m)
                        }
                    })?;
                self.0.work.notify_one();
                return Ok(
                    json!({"id":line.id,"status":line.status,"voice":line.voice,"room":q.settings.room}),
                );
            }
            _ => return Err((404, "Unknown action.")),
        }
        Ok(json!({"ok":true}))
    }
}

impl Service for App {
    fn https_required(&self) -> bool {
        true
    }
    fn handle(&self, r: &Request<'_>, out: &mut Reply<'_>) {
        out.header("Cache-Control", "no-store");
        let (code, val) = match self.api(r, out) {
            Ok(v) => (200, v),
            Err((code, msg)) => (code, json!({"message":msg})),
        };
        out.text(code, "application/json; charset=utf-8", &val.to_string());
    }
}
fn serve(app: App, address: String, mac: String) -> io::Result<()> {
    let mut cfg = Config::new("kotodama", "kotodama.local");
    cfg.origins = vec![
        "https://localhost:9443".into(),
        "https://127.0.0.1:9443".into(),
        "https://kotodama.localhost:9443".into(),
        "https://kotodama.local".into(),
    ];
    cfg.about.title = "Kotodama";
    cfg.about.description = "Household voice service";
    cfg.about.links = &[
        ("shoji", "/api/v1/shoji"),
        ("speak", "/api/v1/speak"),
        ("admin", "/"),
    ];
    cfg.about.hardware = &["speaker:windows"];
    cfg.assets = &[miniframework::web::Asset {
        path: "/index.html",
        mime: "text/html; charset=utf-8",
        raw: include_bytes!("../index.html"),
        gzip: include_bytes!(concat!(env!("OUT_DIR"), "/index.gz")),
        etag: concat!("\"", env!("KOTO_ETAG"), "\""),
        immutable: false,
    }];
    cfg.spa = miniframework::web::Spa::Extensionless;
    cfg.body_limit = 4096;
    let site = Site::new(cfg, app, Identity(mac));
    let tls = Https {
        address,
        cert_pem: fs::read("certs/kotodama.crt")?,
        key_pem: fs::read("certs/kotodama.key")?,
    };
    desktop::serve_https(&site, "127.0.0.1:0", Some(&tls), || {})
}
fn run_speech(shared: Arc<Shared>, speaker: voice::Speaker) {
    loop {
        let mut q = shared.q.lock().unwrap();
        let (item, cancel, volume, index) = loop {
            if let Some(job) = q.take() {
                break job;
            }
            q = shared.work.wait(q).unwrap();
        };
        drop(q);
        let status = speaker
            .say(index, volume, &item.text, || {
                shared.q.lock().unwrap().cancel != cancel
            })
            .unwrap_or("failed");
        if let Some(l) = shared
            .q
            .lock()
            .unwrap()
            .history
            .iter_mut()
            .find(|l| l.id == item.id && l.status == "speaking")
        {
            l.status = status;
        }
    }
}
fn mdns(ip: Ipv4Addr) -> Result<mdns_sd::ServiceDaemon, mdns_sd::Error> {
    use mdns_sd::*;
    let d = ServiceDaemon::new()?;
    d.disable_interface(IfKind::All)?;
    d.enable_interface(IfKind::Addr(ip.into()))?;
    let service = ServiceInfo::new(
        "_https._tcp.local.",
        "Kotodama",
        "kotodama.local.",
        ip.to_string(),
        443,
        &[("about", "/.well-known/miniframework"), ("app", "kotodama")][..],
    )?;
    d.register(service)?;
    Ok(d)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let speaker = voice::Speaker::open()?;
    if speaker.names.is_empty() {
        return Err("No Windows voices installed".into());
    }
    if std::env::args().nth(1).as_deref() == Some("render-test") {
        for (i, name) in speaker.names.iter().enumerate() {
            let path = std::env::current_dir()?.join(format!(".local/test-{i}.wav"));
            speaker.render_test(i, path.to_str().unwrap())?;
            println!("{name} {} bytes", fs::metadata(&path)?.len());
        }
        return Ok(());
    }
    let settings = match fs::read(SETTINGS) {
        Ok(raw) => serde_json::from_slice::<Settings>(&raw)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::initial(&speaker.names),
        Err(e) => return Err(e.into()),
    };
    if !settings.validate(&speaker.names) {
        return Err("Check mixer settings".into());
    }
    let shared = Arc::new(Shared {
        q: Mutex::new(Queue::new(settings, speaker.names.clone())),
        auth: Mutex::new(auth::Auth::load()?),
        work: Condvar::new(),
    });
    let mac = fs::read_to_string(".local/mac")?.trim().to_string();
    let local = App(shared.clone());
    let id = mac.clone();
    thread::spawn(move || {
        if let Err(e) = serve(local, "127.0.0.1:9443".into(), id) {
            eprintln!("Local HTTPS: {e}");
            std::process::exit(1);
        }
    });
    if let Ok(ip) = std::env::var("KOTODAMA_LAN") {
        let ip = ip.parse::<Ipv4Addr>()?;
        if !ip.is_private() {
            return Err("Private LAN address required".into());
        }
        let lan = App(shared.clone());
        // A proxy on this PC owns port 443 and passes it to the local listener.
        let proxied = std::env::var_os("KOTODAMA_PROXIED").is_some();
        thread::spawn(move || {
            let _discovery = mdns(ip).map_err(|e| eprintln!("Discovery: {e}"));
            if proxied {
                loop {
                    thread::park();
                }
            }
            if let Err(e) = serve(lan, format!("{ip}:443"), mac) {
                eprintln!("LAN HTTPS: {e}");
            }
        });
    }
    run_speech(shared, speaker);
    Ok(())
}
