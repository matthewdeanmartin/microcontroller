use crate::{
    access::Access,
    engine::{tools, Engine, Job},
    gallary,
    router::{Router, MODELS, RUN, YEAR},
    runs::{self, Book, Monitor, Receipt},
    state::{now, Vault},
    Result, Scope,
};
use miniframework::{fetch::Fetch, web::Asset, Config, Reply, Request, Service};
use serde_json::{json, Value};
use shoji_ui::{Control, Screen};
use std::{
    path::Path,
    sync::{
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex,
    },
    time::Duration,
};

pub fn config() -> Config {
    let mut c = Config::new("tsukumogami", "tsuku.local");
    c.origins.clear();
    c.about.title = "Tsukumogami";
    c.about.description = "Local workflows and a bounded household agent";
    c.about.links = &[("shoji", shoji_ui::PATH), ("admin", "/")];
    c.assets = &[Asset {
        path: "/index.html",
        mime: "text/html; charset=utf-8",
        raw: include_bytes!("../index.html"),
        gzip: include_bytes!(concat!(env!("OUT_DIR"), "/index.gz")),
        etag: concat!("\"", env!("TSUKU_ETAG"), "\""),
        immutable: false,
    }];
    c
}
struct Command {
    run: Option<(Job, Monitor)>,
    path: String,
    body: Value,
    reply: SyncSender<Result<Value>>,
}
pub struct App {
    book: Book,
    access: Mutex<Access>,
    engine: Arc<Mutex<Engine>>,
    worker: SyncSender<Command>,
}
fn scope(s: &str) -> Result<Scope> {
    match s {
        "personal" => Ok(Scope::Personal),
        "ops" => Ok(Scope::Ops),
        _ => Err("Unknown workspace".into()),
    }
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}
fn command(e: &mut Engine, path: &str, b: Value) -> Result<Value> {
    let text = field(&b, "text");
    match path {
        "/api/v1/voice-key" => {
            e.router.set_voice_key(
                b["key"].as_str().ok_or("Missing voice key")?,
                field(&b, "host"),
            )?;
            Ok(json!({"enabled": e.router.voice_key().is_some()}))
        }
        "/api/v1/speak" => {
            // Explicit paired-user action. Never expose the key, URL or speaker to the model.
            use miniframework::fetch::Outgoing;
            if text.trim().is_empty()
                || text.chars().count() > 240
                || text.chars().any(char::is_control)
            {
                return Err("Use a single line of 1 to 240 characters".into());
            }
            let (host, key) = e
                .router
                .voice_key()
                .ok_or("Connect Kotodama from the owner computer first")?;
            let payload =
                serde_json::to_vec(&json!({"text":text})).map_err(|_| "Invalid message")?;
            let auth = format!("Bearer {key}");
            let reply = e
                .peers
                .send(&Outgoing {
                    url: &format!("https://{host}/api/v1/speak"),
                    method: "POST",
                    limit: 1024,
                    body: &payload,
                    headers: &[
                        ("Authorization", &auth),
                        ("Content-Type", "application/json"),
                        ("Accept", "application/json"),
                    ],
                })
                .map_err(|_| "Kotodama connection failed. Check the host and Wi-Fi.")?;
            if reply.status != 200 {
                return Err(format!(
                    "Kotodama declined the message (HTTP {})",
                    reply.status
                ));
            }
            let response: Value =
                serde_json::from_slice(&reply.body).map_err(|_| "Invalid Kotodama response")?;
            Ok(json!({"status":response["status"],"room":response["room"]}))
        }
        "/api/v1/peers" => e.vault.commit(|s| {
            let name = field(&b, "name");
            if !crate::engine::valid_peer(name) {
                return Err("Expected a single lowercase host label".into());
            }
            s.peers.retain(|n| n != name);
            if b["allow"].as_bool().ok_or("Expected allow")? {
                if s.peers.len() >= 24 {
                    return Err("Peer inventory full".into());
                }
                s.peers.push(name.into());
            }
            Ok(json!({"peers":s.peers}))
        }),
        "/api/v1/key" => {
            let k = b["key"].as_str().ok_or("Missing credential")?.trim();
            if b.get("persist").is_some_and(|v| !v.is_boolean()) {
                return Err("Invalid persistence setting".into());
            }
            e.router
                .configure(k, b["persist"].as_bool().unwrap_or(false))?;
            Ok(json!({"armed":!k.is_empty(),"persistent":e.router.persistent}))
        }
        "/api/v1/profile" => e.vault.commit(|s| {
            let model = field(&b, "model");
            if !MODELS.contains(&model) || text.is_empty() || text.len() > 900 {
                return Err("Check soul and model".into());
            }
            s.soul = text.into();
            s.model = model.into();
            Ok(json!({"saved":true}))
        }),
        "/api/v1/memory" => e.vault.commit(|s| {
            if text.is_empty() || text.len() > 800 {
                return Err("Memory needs 1–800 bytes".into());
            }
            s.log(scope(field(&b, "scope"))?, "memory", text);
            Ok(json!({"saved":true}))
        }),
        "/api/v1/schedule" => e.vault.commit(|s| {
            let id = s.schedule(
                scope(field(&b, "scope"))?,
                field(&b, "task"),
                b["at"].as_u64().ok_or("Missing UTC time")?,
                b["every"].as_u64().unwrap_or(0),
                text,
                now(),
            )?;
            Ok(json!({"id":id}))
        }),
        "/api/v1/cancel" => e.vault.commit(|s| {
            let id = b["id"].as_u64().ok_or("Missing task ID")?;
            let space = scope(field(&b, "scope"))?;
            let i = s
                .alarms
                .iter()
                .position(|a| a.scope == space && a.id == id)
                .ok_or("No such task")?;
            s.alarms.remove(i);
            Ok(json!({"cancelled":id}))
        }),
        _ => Err("Unknown operation".into()),
    }
}
impl App {
    pub fn start(
        dir: &Path,
        digest: String,
        peers: Box<dyn Fetch>,
        public: Box<dyn Fetch>,
        credentials: Box<dyn miniframework::kv::Kv>,
    ) -> Result<Self> {
        let mut vault = Vault::open(dir)?;
        let book = runs::restore(&mut vault.state);
        let engine = Arc::new(Mutex::new(Engine {
            vault,
            router: Router::open(dir, public).with_credentials(credentials),
            peers,
        }));
        let work = engine.clone();
        let (worker, rx) = sync_channel::<Command>(1);
        // All work that can reach flash runs on this internal-RAM stack.
        std::thread::Builder::new()
            .stack_size(if cfg!(target_os = "espidf") {
                56 * 1024
            } else {
                2 * 1024 * 1024
            })
            .spawn(move || loop {
                let req = match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(req) => Some(req),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                };
                let Ok(mut e) = work.lock() else { break };
                if let Some(req) = req {
                    if let Some((job, m)) = req.run {
                        let outcome = e.tracked(job, Some(m.clone()));
                        m.publish(&e.vault.state, &outcome);
                    } else {
                        let result = command(&mut e, &req.path, req.body);
                        let _ = req.reply.send(result);
                    }
                }
                if e.wake(now()).is_err() {
                    eprintln!("Task deferred. Check storage.");
                }
            })
            .map_err(|_| "Worker unavailable")?;
        Ok(Self {
            access: Mutex::new(Access::new(digest)),
            engine,
            book,
            worker,
        })
    }
    fn api(&self, r: &Request<'_>, out: &mut Reply<'_>) -> std::result::Result<(), (u16, String)> {
        let bad = |m: &str| (400, m.to_string());
        let auth = || (401, "Pair this client first".to_string());
        let busy = || (503, "Working. Refresh shortly.".to_string());
        let cookie = r.header("Cookie");
        let mut access = self.access.lock().map_err(|_| busy())?;
        let owner = access.owner(r.header("Authorization"));
        let logged = owner || access.session(cookie);
        if r.method == "GET" && r.path == shoji_ui::PATH && !logged {
            let mut s = Screen::new(
                "Tsukumogami",
                &[("Pair", "?page=login"), ("About", "?page=about")],
            );
            if r.param("page").as_deref() == Some("about") {
                s.text(
                    "Household spirit",
                    "The journal, clock, reminders, tools and workflows run on this board.",
                );
                s.text(
                    "Cloud",
                    "Agent turns require an OpenRouter key and permission for that run.",
                );
                s.text(
                    "Access",
                    "One-time pairing codes come from the owner workstation.",
                );
                out.wire(r, &s);
                return Ok(());
            }
            s.text(
                "Pair this window",
                "Run make pair on the owner PC. The code lasts three minutes.",
            );
            s.field("Pairing code", "code", true);
            s.submit("Enter", "/api/v1/login");
            out.wire(r, &s);
            return Ok(());
        }
        if r.method == "POST" {
            if r.header("Content-Type").split(';').next() != Some("application/json") {
                return Err(bad("Expected JSON"));
            }
            let mut b: Value =
                serde_json::from_slice(&r.body_bytes().map_err(|_| bad("Body too large"))?)
                    .map_err(|_| bad("Expected JSON object"))?;
            if b["cloud"] == "yes" {
                b["cloud"] = json!(true);
            }
            if !b.is_object() {
                return Err(bad("Expected object"));
            }
            match r.path {
                "/api/v1/pair" if owner => {
                    send(out, 200, json!({"code":access.issue().map_err(|_|busy())?}));
                    return Ok(());
                }
                "/api/v1/login" => {
                    let id = access.login(field(&b, "code")).map_err(|s| (403, s))?;
                    let secure = if r.secure { "; Secure" } else { "" };
                    out.header(
                        "Set-Cookie",
                        format!(
                            "tsuku={id}; Path=/; HttpOnly; SameSite=Strict; Max-Age=43200{secure}"
                        ),
                    );
                    send(out, 200, json!({"paired":true}));
                    return Ok(());
                }
                "/api/v1/logout" => {
                    access.logout(cookie);
                    out.header(
                        "Set-Cookie",
                        "tsuku=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
                    );
                    send(out, 200, json!({}));
                    return Ok(());
                }
                "/api/v1/revoke" if owner => {
                    access.revoke();
                    send(out, 200, json!({}));
                    return Ok(());
                }
                "/api/v1/peers" | "/api/v1/key" | "/api/v1/pair" | "/api/v1/revoke"
                | "/api/v1/voice-key"
                    if !owner =>
                {
                    return Err(auth())
                }
                _ => {}
            }
            if !logged {
                return Err(auth());
            }
            drop(access);
            if matches!(r.path, "/api/v1/run" | "/api/v1/gallary") {
                let id = match b.as_object_mut().unwrap().remove("request_id") {
                    None => String::new(),
                    Some(Value::String(id)) if !id.is_empty() => id,
                    _ => return Err(bad("Invalid request ID")),
                };
                let (job, title) = if r.path == "/api/v1/gallary" {
                    let space = scope(field(&b, "scope")).map_err(|m| (400, m))?;
                    let recipe =
                        gallary::lookup(space, field(&b, "recipe")).map_err(|m| (400, m))?;
                    (
                        gallary::build(recipe, field(&b, "input"), b["cloud"] == true)
                            .map_err(|m| (400, m))?,
                        recipe.name,
                    )
                } else {
                    let job: Job = serde_json::from_value(b).map_err(|_| bad("Invalid job"))?;
                    let title = match job.mode.as_str() {
                        "agent" => "Agent turn",
                        "watch" => "Household check",
                        "review" => "Local review",
                        _ => "Workflow",
                    };
                    (job, title)
                };
                let row = Receipt::new(id, &job, title).map_err(|m| (400, m))?;
                let replay = |rows: &[Receipt]| runs::duplicate(rows, &row).map_err(|m| (409, m));
                let existing = replay(&self.book.lock().map_err(|_| busy())?[..])?;
                if let Some(v) = existing {
                    send(out, 202, v);
                    return Ok(());
                }

                if job.text.len() > 800 || job.mode == "agent" && job.text.trim().is_empty() {
                    return Err(bad("Enter a goal of at most 800 bytes"));
                }
                if job.mode == "watch" && job.scope != Scope::Ops {
                    return Err(bad("Use the operations workspace"));
                }
                if job.mode == "agent" && !job.cloud {
                    return Err(bad("Opt into cloud for this turn"));
                }
                if job.mode == "workflow" {
                    let guard = self.engine.try_lock().map_err(|_| busy())?;
                    crate::engine::plan(&guard.vault.state.peers, job.scope, &job.steps)
                        .map_err(|m| (400, m))?;
                    let count = job.steps.iter().filter(|s| s.tool == "write").count();
                    if count > 4 || count > 0 && !job.cloud {
                        return Err(bad("Check cloud consent and step count"));
                    }
                }
                if !matches!(job.mode.as_str(), "agent" | "review" | "watch" | "workflow") {
                    return Err(bad("Unknown execution mode"));
                }
                let mut rows = self.book.lock().map_err(|_| busy())?;
                let response = if let Some(v) = replay(&rows)? {
                    v
                } else {
                    let m = Monitor {
                        book: self.book.clone(),
                        id: row.id.clone(),
                    };
                    self.worker
                        .try_send(Command {
                            run: Some((job, m)),
                            path: String::new(),
                            body: Value::Null,
                            reply: sync_channel(1).0,
                        })
                        .map_err(|_| busy())?;
                    rows.insert(0, row.clone());
                    row.public()
                };
                drop(rows);
                send(out, 202, response);
                return Ok(());
            }
            let (tx, rx) = sync_channel(1);
            self.worker
                .try_send(Command {
                    run: None,
                    path: r.path.into(),
                    body: b,
                    reply: tx,
                })
                .map_err(|_| busy())?;
            let answer = rx
                .recv_timeout(Duration::from_secs(if r.path == "/api/v1/speak" {
                    12
                } else {
                    3
                }))
                .map_err(|_| busy())?
                .map_err(|s| (400, s))?;
            send(out, 200, answer);
            return Ok(());
        }
        if !logged {
            return Err(auth());
        }
        drop(access);
        if r.method != "GET" {
            return Err((405, "Use GET or POST".into()));
        }
        let space =
            scope(r.param("scope").as_deref().unwrap_or("personal")).map_err(|m| (400, m))?;
        let requested = r.param("id");
        let latest = || -> std::result::Result<Value, (u16, String)> {
            Ok(self
                .book
                .lock()
                .map_err(|_| busy())?
                .iter()
                .find(|x| x.scope == space && requested.as_ref().is_none_or(|id| *id == x.id))
                .map(Receipt::public)
                .unwrap_or(Value::Null))
        };
        if r.path == "/api/v1/runs" {
            let receipt = latest()?;
            if receipt.is_null() && requested.is_some() {
                return Err((404, "Run not found".into()));
            }
            send(out, 200, receipt);
            return Ok(());
        }
        let Ok(e) = self.engine.try_lock() else {
            if r.path == shoji_ui::PATH {
                let mut s = Screen::new("Tsukumogami", &[]);
                let run = latest()?;
                if run.is_null() {
                    s.text("Working", "Refresh in a moment.");
                } else {
                    s.text(
                        field(&run, "title"),
                        format!(
                            "{} · {} · #{}",
                            field(&run, "phase"),
                            field(&run, "detail"),
                            &field(&run, "id")[..8]
                        ),
                    );
                }
                s.go(
                    "Refresh journal",
                    if space == Scope::Ops {
                        "?page=home&scope=ops"
                    } else {
                        "?page=home&scope=personal"
                    },
                );
                out.wire(r, &s);
                return Ok(());
            }
            return Err(busy());
        };
        let state = &e.vault.state;
        match r.path {
            "/api/v1/state" => {
                let history: Vec<_> = state
                    .entries
                    .iter()
                    .rev()
                    .filter(|x| x.scope == space)
                    .take(28)
                    .collect();
                let alarms: Vec<_> = state.alarms.iter().filter(|x| x.scope == space).collect();
                send(
                    out,
                    200,
                    json!({"scope":space,"last":latest()?,"gallary":gallary::RECIPES.iter().filter(|r|r.scope==space).collect::<Vec<_>>(),"now":now(),"model":state.model,"soul":state.soul,"models":MODELS,
          "peers":if space==Scope::Ops{e.vault.state.peers.clone()}else{vec![]},"history":history,"alarms":alarms,"armed":!e.router.key.is_empty()&&!e.router.locked,"persistent":e.router.persistent,"meter":e.router.meter,
          "run_nano":RUN,"annual_nano":YEAR,"tools":tools(space,false).collect::<Vec<_>>(),"seq":state.seq}),
                );
            }
            "/api/v1/search" => send(
                out,
                200,
                json!(state.find(space, &r.param("q").unwrap_or_default(), 16)),
            ),
            shoji_ui::PATH => out.wire(
                r,
                &screen(&e, space, r.param("page").as_deref().unwrap_or("home")),
            ),
            _ => return Err((404, "Unknown endpoint".into())),
        }
        Ok(())
    }
}
fn send(out: &mut Reply<'_>, status: u16, v: Value) {
    out.text(status, "application/json; charset=utf-8", &v.to_string())
}
impl Service for App {
    fn https_required(&self) -> bool {
        cfg!(target_os = "espidf")
    }
    fn handle(&self, r: &Request<'_>, out: &mut Reply<'_>) {
        out.header("Cache-Control", "no-store");
        if let Err((status, message)) = self.api(r, out) {
            send(out, status, json!({"message":message}));
        }
    }
}
fn screen(e: &Engine, scope: Scope, page: &str) -> Screen {
    let id = if scope == Scope::Personal {
        "personal"
    } else {
        "ops"
    };
    let mut s = Screen::new(
        "Tsukumogami",
        &[
            ("Personal", "?page=home&scope=personal"),
            ("Operations", "?page=home&scope=ops"),
        ],
    );
    s.account = format!("Paired · {id}");
    let state = &e.vault.state;
    let home = format!("?page=home&scope={id}");
    let go = |s: &mut Screen, text: &str, p: &str| s.go(text, &format!("?page={p}&scope={id}"));
    let constant = |s: &mut Screen, name: &str, value: &str| {
        s.controls.push(Control {
            kind: "constant".into(),
            name: name.into(),
            value: value.into(),
            ..Default::default()
        })
    };
    let submit = |s: &mut Screen, label: &str, path: &str| {
        if matches!(path, "/api/v1/run" | "/api/v1/gallary") {
            let Ok(token) = crate::access::token() else {
                s.text("Error", "Please reopen this form.");
                return;
            };
            constant(s, "request_id", &token[..32]);
        }
        s.submit(label, path);
        s.controls.last_mut().unwrap().next = home.clone();
    };
    s.text(
        "OpenRouter",
        format!(
            "{} · ${:.6} / $1.00 · {}",
            state.model,
            e.router.meter.spent_nano as f64 / 1e9,
            if e.router.key.is_empty() || e.router.locked {
                "locked"
            } else {
                "armed"
            }
        ),
    );
    if page == "home" {
        if let Some(run) = state.receipts.iter().find(|r| r.scope == scope) {
            s.text(
                &run.title,
                format!("{} · {} · #{}", run.phase, run.detail, &run.id[..8]),
            );
        }
        go(&mut s, "Gallary", "gallary");
        go(&mut s, "Remember", "memory");
        go(&mut s, "Remind me", "alarm");
        go(&mut s, "Speak through Kotodama", "speak");
        go(&mut s, "Run local review", "review");
        if scope == Scope::Ops {
            go(&mut s, "Check household", "watch");
        }
        if !e.router.key.is_empty() && !e.router.locked {
            go(&mut s, "Ask with OpenRouter", "ask");
        }
        for a in state.alarms.iter().filter(|a| a.scope == scope) {
            s.date(&a.text, a.at);
        }
        for x in state
            .entries
            .iter()
            .rev()
            .filter(|x| x.scope == scope)
            .take(15)
        {
            s.text(&x.kind, &x.text);
        }
        submit(&mut s, "Sign out", "/api/v1/logout");
    } else {
        constant(&mut s, "scope", id);
        if page == "gallary" {
            for r in gallary::RECIPES.iter().filter(|r| r.scope == scope) {
                go(&mut s, r.name, r.id);
                s.text(if r.cloud { "OpenRouter" } else { "Local" }, r.description);
            }
            return s;
        }
        if let Ok(r) = gallary::lookup(scope, page) {
            s.text(r.name, r.description);
            constant(&mut s, "recipe", r.id);
            if r.peer {
                s.text("Trusted services", state.peers.join(", "));
            }
            if !r.field.is_empty() {
                s.field(r.field, "input", false);
            }
            if r.cloud {
                s.text("OpenRouter","Shares the soul, task inputs and step results. Investigation also shares recent entries.");
                if e.router.key.is_empty() || e.router.locked {
                    s.text("Locked", "Use make arm on the owner PC.");
                    return s;
                }
                constant(&mut s, "cloud", "yes");
            }
            submit(
                &mut s,
                if r.cloud {
                    "Allow OpenRouter and go"
                } else {
                    "Go"
                },
                "/api/v1/gallary",
            );
            return s;
        }
        match page {
            "speak" => {
                s.text(
                    "Kotodama",
                    "Send this line to the room speaker. Quiet hours apply.",
                );
                s.field("Announcement", "text", false);
                submit(&mut s, "Speak", "/api/v1/speak");
            }
            "memory" => {
                s.field("Remember", "text", false);
                submit(&mut s, "Save", "/api/v1/memory");
            }
            "alarm" => {
                s.field("Reminder", "text", false);
                s.controls.push(Control {
                    kind: "datetime".into(),
                    label: "When".into(),
                    name: "at".into(),
                    ..Default::default()
                });
                constant(&mut s, "task", "reminder");
                submit(&mut s, "Schedule", "/api/v1/schedule");
            }
            "review" | "watch" => {
                constant(&mut s, "mode", page);
                s.field("Topic", "text", false);
                submit(&mut s, "Run locally", "/api/v1/run");
            }
            "ask" => {
                s.text("Cloud","Shares this workspace's recent entries, soul, goal and tool results with OpenRouter. Up to four calls.");
                constant(&mut s, "mode", "agent");
                constant(&mut s, "cloud", "yes");
                s.field("Goal", "text", false);
                submit(&mut s, "Allow this turn", "/api/v1/run");
            }
            _ => s.text("Page", "Unknown screen"),
        }
    }
    s
}
