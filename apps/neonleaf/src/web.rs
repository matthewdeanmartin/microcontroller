use super::*;
use miniframework::{web::Asset, Config, Reply, Request, Service};
use shoji_ui::{Control, Screen};
use std::sync::{Arc, Mutex};
pub type Shared = Arc<Mutex<Reader>>;
pub struct App(pub Shared, pub &'static str);
pub fn config() -> Config {
    let mut c = Config::new("neonleaf", "neonleaf.local");
    c.origins.clear();
    c.body_limit = 24 * 1024;
    c.response_limit = 96 * 1024;
    c.about.title = "Neonleaf";
    c.about.description = "Pocket bookshelf and touch reader";
    c.about.links = &[("shoji", shoji_ui::PATH), ("admin", "/")];
    c.assets = &[Asset {
        path: "/index.html",
        mime: "text/html; charset=utf-8",
        raw: include_bytes!("../index.html"),
        gzip: include_bytes!(concat!(env!("OUT_DIR"), "/index.gz")),
        etag: concat!("\"", env!("NEONLEAF_ETAG"), "\""),
        immutable: false,
    }];
    c
}
fn screen(r: &Reader, q: &Request<'_>) -> Screen {
    let mut s = Screen::new(
        "Neonleaf",
        &[
            ("Books", "?page=home"),
            ("Reader", "?page=read"),
            ("Presets", "?page=presets"),
        ],
    );
    let page = q.param("page").unwrap_or_default();
    let constant = |s: &mut Screen, name: &str, value: String| {
        s.controls.push(Control {
            kind: "constant".into(),
            name: name.into(),
            value,
            ..Default::default()
        })
    };
    let submit = |s: &mut Screen, label: &str, action: &str| {
        s.submit(label, &format!("/api/v1/control/{action}"));
        s.controls.last_mut().unwrap().next = if action == "shelf" {
            "?page=home"
        } else {
            "?page=read"
        }
        .into();
    };
    s.account = format!(
        "{} books · {} KiB used",
        r.shelf.books.len(),
        r.used() / 1024
    );
    if page == "presets" {
        if let Some((i, p)) = q
            .param("preset")
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| style::PERSONAS.get(i).map(|p| (i, p)))
        {
            s.text(p.name, p.about);
            constant(&mut s, "n", i.to_string());
            s.submit("Apply globally", "/api/v1/control/persona");
            s.controls.last_mut().unwrap().next = "?page=presets".into();
        } else {
            s.text(
                "Global presets",
                "A book with its own profile keeps those settings.",
            );
            let large = r.shelf.large_buttons;
            constant(&mut s, "n", usize::from(!large).to_string());
            s.submit(
                if large {
                    "Use standard buttons"
                } else {
                    "Use large buttons"
                },
                "/api/v1/control/buttons",
            );
            s.controls.last_mut().unwrap().next = "?page=presets".into();
            for (i, p) in style::PERSONAS.iter().enumerate() {
                let mark = if p.style == r.shelf.style {
                    " · current"
                } else {
                    ""
                };
                s.go(
                    &format!("{} · {}{mark}", p.name, p.hint),
                    &format!("?page=presets&preset={i}"),
                )
            }
        }
    } else if page == "read" && r.book().is_some() {
        s.text(&r.book().unwrap().title, r.current().join("\n"));
        s.text("Page", format!("{} of {}", r.page + 1, r.pages.len()));
        submit(&mut s, "Previous", "back");
        submit(&mut s, "Next", "next");
        submit(&mut s, "Type size", "size");
        submit(&mut s, "Paper / night", "theme");
        submit(&mut s, "Show clock", "clock");
        submit(&mut s, "Show shelf on device", "shelf");
        s.field("Jump to page", "n", false);
        submit(&mut s, "Go", "goto");
    } else if let Some(b) = q
        .param("book")
        .and_then(|id| r.shelf.books.iter().find(|b| id == b.id.to_string()))
    {
        s.text("Title", &b.title);
        constant(&mut s, "n", b.id.to_string());
        submit(&mut s, "Open on Neonleaf", "open");
    } else {
        s.text("Shelf","Open a book to read together with the touch display. Import books at https://neonleaf.local/");
        for b in &r.shelf.books {
            s.go(&b.title, &format!("?book={}", b.id))
        }
        s.submit("Sign out", "/api/v1/logout");
    }
    s
}
fn json_reply(out: &mut Reply<'_>, status: u16, x: Value) {
    out.text(status, "application/json; charset=utf-8", &x.to_string())
}
impl Service for App {
    fn https_required(&self) -> bool {
        cfg!(target_os = "espidf")
    }
    fn handle(&self, q: &Request<'_>, out: &mut Reply<'_>) {
        out.header("Cache-Control", "no-store");
        let mut r = self.0.lock().unwrap_or_else(|p| p.into_inner());
        r.tick();
        let cookie = q
            .header("Cookie")
            .split(';')
            .find_map(|c| c.trim().strip_prefix("leaf="))
            .unwrap_or("");
        let owner = q
            .header("Authorization")
            .strip_prefix("Bearer ")
            .is_some_and(|token| {
                token.len() == 64 && format!("{:x}", Sha256::digest(token.as_bytes())) == self.1
            });
        r.sessions.retain(|(_, t)| t.elapsed().as_secs() < 86400);
        let remembered = r.trust.check(q);
        let allowed =
            owner || remembered.is_some() || r.sessions.iter().any(|(id, _)| cookie == id);
        let error = |out: &mut Reply<'_>, status, msg: &str| {
            json_reply(out, status, json!({"message":msg}))
        };
        if q.method == "GET" && q.path == shoji_ui::PATH {
            if allowed {
                out.wire(q, &screen(&r, q))
            } else {
                let mut s = Screen::new(
                    "Neonleaf",
                    &[("Pair", "?page=login"), ("About", "?page=about")],
                );
                if q.param("page").as_deref() == Some("about") {
                    s.text("Pocket library","Your books, bookmarks and display settings live on the reader. Tap a title to start reading.");
                    s.text("Import","Pair at https://neonleaf.local/ to add UTF-8 text or DRM-free EPUBs. Use make send in Git Bash for offline USB transfer.");
                    out.wire(q, &s);
                    return;
                }
                s.text("Pair", "Tap Connect on the reader’s shelf for a code.");
                s.field("Screen code", "code", true);
                s.submit("Pair", "/api/v1/login");
                out.wire(q, &s)
            }
            return;
        }
        if !allowed && q.path != "/api/v1/login" {
            return error(out, 401, "Pair with the reader first");
        }
        if q.method == "GET" && q.path == "/api/v1/state" {
            let mut data = r.state();
            data["remembered"] = json!(remembered.is_some());
            return json_reply(out, 200, data);
        }
        if q.method != "POST"
            || q.header("Content-Type").split(';').next() != Some("application/json")
        {
            return error(out, 400, "Expected JSON POST");
        }
        let Some(body) = q
            .body_bytes()
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
        else {
            return error(out, 400, "Expected an object");
        };
        if owner && q.path == "/api/v1/pair" {
            r.pair();
            return json_reply(out, 200, json!({"code":r.pairing.as_ref().unwrap().0}));
        }
        if q.path == "/api/v1/login" {
            let ok = if let Some((code, _, tries)) = &mut r.pairing {
                *tries -= 1;
                let ok = body["code"] == *code;
                if *tries == 0 || ok {
                    r.pairing = None;
                    r.revision += 1
                }
                ok
            } else {
                false
            };
            if !ok {
                return error(out, 403, "Check the code on your reader");
            }
            let remember = body["remember"] == true;
            let (id, age) = if remember {
                let name = body["device"].as_str().unwrap_or_default();
                match r.trust.issue(name, remembered) {
                    Ok(id) => (id, trust::LIFETIME),
                    Err(e) => return error(out, 400, &e),
                }
            } else {
                let id = random();
                if r.sessions.len() >= 6 {
                    r.sessions.remove(0);
                }
                r.sessions.push((id.clone(), Instant::now()));
                (id, 86400)
            };
            let secure = if q.secure { "; Secure" } else { "" };
            out.header(
                "Set-Cookie",
                format!("leaf={id}; HttpOnly; SameSite=Strict; Path=/; Max-Age={age}{secure}"),
            );
            return json_reply(out, 200, json!({"paired":true,"remembered":remember}));
        }
        let n = body["n"]
            .as_u64()
            .or_else(|| body["n"].as_str()?.parse().ok())
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0);
        let result = match q.path {
            "/api/v1/logout" => {
                if let Some(slot) = remembered {
                    if let Err(e) = r.trust.forget(Some(slot)) {
                        return error(out, 500, &e);
                    }
                    r.revision += 1;
                }
                r.sessions.retain(|(id, _)| id != cookie);
                out.header("Set-Cookie", "leaf=; Max-Age=0; Path=/");
                Ok(json!({}))
            }
            "/api/v1/revoke" if owner => {
                if let Err(e) = r.trust.forget(None) {
                    return error(out, 500, &e);
                }
                r.sessions.clear();
                r.pairing = None;
                r.devices = None;
                r.revision += 1;
                Ok(json!({"revoked":true}))
            }
            "/api/v1/import" => r.import(&body),
            "/api/v1/font" | "/api/v1/style" | "/api/v1/meta" | "/api/v1/calendar"
            | "/api/v1/goals" | "/api/v1/chapters" | "/api/v1/contents" | "/api/v1/export"
            | "/api/v1/image" | "/api/v1/cover" => r.library(&q.path[8..], &body),
            "/api/v1/control" => r
                .control(body["action"].as_str().unwrap_or(""), n)
                .map(|_| {
                    let mut data = r.state();
                    data["remembered"] = json!(remembered.is_some());
                    data
                }),
            path if path.starts_with("/api/v1/control/") => {
                r.control(&path[16..], n).map(|_| json!({"ok":true}))
            }
            _ => return error(out, 404, "Unknown path"),
        };
        match result {
            Ok(v) => json_reply(out, 200, v),
            Err(e) => error(out, 400, &e),
        }
    }
}
