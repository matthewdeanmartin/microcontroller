//! The tracker's HTTP API (`/api/v1`). Every route answers in the format the
//! client negotiates (`?fmt=` or `Accept`); see `API.md`.
use crate::auth::{Auth, Scope};
use crate::messages::*;
use crate::tracker::{Filter, Tracker};
use miniframework::ops::{Check, Status};
use miniframework::wire::{self, Format, Message, Schema};
use miniframework::{wall_ms, ApiError, Reply, Request, Service};
use std::sync::Mutex;

pub struct App {
    pub tracker: Mutex<Tracker>,
    pub auth: Auth,
    /// Network updates, where the board (or desktop) supports them.
    pub updates: Option<crate::updates::Updates>,
}

/// The largest upload `POST /api/v1/ota` takes: a 3 MiB slot plus the header.
const OTA_BODY: usize = 3 * 1024 * 1024 + 8192;

/// Writes need a real time: an issue dated 1970 helps nobody.
fn now() -> Result<u64, ApiError> {
    wall_ms().ok_or_else(|| ApiError::new(503, "clock_unset", "The clock is not set yet"))
}

fn id(part: &str) -> Result<u32, ApiError> {
    part.parse()
        .map_err(|_| ApiError::bad_request("issue id must be a number"))
}

fn filter(req: &Request<'_>) -> Result<Filter, ApiError> {
    let text = |name: &str| {
        req.param(name)
            .map(|v| v.into_owned())
            .filter(|v| !v.is_empty())
    };
    Ok(Filter {
        state: text("state").unwrap_or_else(|| "open".into()),
        labels: text("label")
            .map(|l| {
                l.split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        assignee: text("assignee"),
        priority: text("priority"),
        fingerprint: text("fingerprint"),
        q: text("q"),
        limit: req.param_num::<usize>("limit")?.unwrap_or(50).clamp(1, 200),
        offset: req.param_num::<usize>("offset")?.unwrap_or(0),
    })
}

impl App {
    // The existing list and detail routes allow public reads. Keep every
    // mutation on the authenticated tracker API.
    fn screen(&self, req: &Request<'_>) -> Result<shoji_ui::Screen, ApiError> {
        let mut screen = shoji_ui::Screen::new(
            "Issue Tracker",
            &[
                ("Open", "?state=open"),
                ("Closed", "?state=closed"),
                ("All", "?state=all"),
            ],
        );
        let tracker = self.tracker.lock().unwrap();
        if let Some(id) = req.param_num::<u32>("id")? {
            if let Some(issue) = tracker.get(id) {
                screen.text(&format!("#{id}"), &issue.title);
                screen.text("Status", &issue.state);
                for (label, value) in [
                    ("Priority", &issue.priority),
                    ("Resolution", &issue.resolution),
                    ("Assigned to", &issue.assignee),
                    ("Reported by", &issue.reporter),
                ] {
                    if !value.is_empty() {
                        screen.text(label, value);
                    }
                }
                if !issue.labels.is_empty() {
                    screen.text("Labels", issue.labels.join(", "));
                }
                screen.date("Last update", issue.updated.max(issue.last_seen) / 1000);
                screen.text("Reports", issue.count);
                screen.text(
                    "Description",
                    issue.body.chars().take(1500).collect::<String>(),
                );
                for c in issue.comments.iter().rev().take(5) {
                    screen.date(&c.kind, c.at / 1000);
                    screen.text(&c.author, c.body.chars().take(500).collect::<String>());
                }
            } else {
                screen.text("Issue", "No longer available");
            }
        } else {
            const PAGE: usize = 10;
            let offset = req.param_num::<usize>("offset")?.unwrap_or(0);
            let state = match req.param("state").as_deref() {
                Some("closed") => "closed",
                Some("all") => "all",
                _ => "open",
            };
            let list = tracker.list(&Filter {
                state: state.into(),
                limit: PAGE,
                offset,
                ..Default::default()
            });
            if offset > 0 {
                screen.go(
                    "Previous",
                    &format!("?state={state}&offset={}", offset.saturating_sub(PAGE)),
                );
            }
            if list.issues.is_empty() {
                screen.text("Issues", "No matching issues");
            }
            for item in list.issues {
                screen.row(
                    &format!("#{} {}", item.id, item.title),
                    format!("{} {}", item.state, item.priority).trim(),
                    item.updated.max(item.last_seen) / 1000,
                    &format!("?id={}", item.id),
                );
            }
            if offset.saturating_add(PAGE) < list.total as usize {
                screen.go("Next", &format!("?state={state}&offset={}", offset + PAGE));
            }
        }
        Ok(screen)
    }

    fn route(&self, req: &Request<'_>, reply: &mut Reply<'_>) -> Result<(), ApiError> {
        if let Some(parts) = req.rest("/api/v1/issues") {
            return self.issues(req, reply, &parts);
        }
        match (req.method, req.path) {
            ("GET", shoji_ui::PATH) => reply.wire(req, &self.screen(req)?),
            ("GET", "/api/v1/labels") => {
                reply.wire(req, &self.tracker.lock().unwrap().labels());
            }
            ("GET", "/api/v1/whoami") => {
                let caller = self
                    .auth
                    .require(req, Scope::Report, wall_ms().unwrap_or(0))?;
                reply.wire(
                    req,
                    &Whoami {
                        name: caller.name,
                        scope: caller.scope.name().into(),
                    },
                );
            }
            ("POST", "/api/v1/import") => {
                // The other half of /export: JSON lines of issues.
                self.auth.require(req, Scope::Admin, 0)?;
                let body = req.body_bytes()?;
                let text = std::str::from_utf8(&body)
                    .map_err(|_| ApiError::bad_request("an export is UTF-8 JSON lines"))?;
                let mut tracker = self.tracker.lock().unwrap();
                let (mut added, mut skipped) = (0, 0);
                for (n, line) in text
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| !l.trim().is_empty())
                {
                    let issue: Issue = wire::decode(Format::Json, line.as_bytes())
                        .map_err(|e| ApiError::bad_request(format!("line {}: {e}", n + 1)))?;
                    if tracker.restore(issue)? {
                        added += 1;
                    } else {
                        skipped += 1;
                    }
                }
                reply.wire(req, &Imported { added, skipped });
            }
            ("GET", "/api/v1/ota") => {
                let status = match &self.updates {
                    None => OtaStatus {
                        reason: "this build has no network updates".into(),
                        ..Default::default()
                    },
                    Some(u) => {
                        let s = u.status();
                        OtaStatus {
                            available: s.available,
                            reason: s.reason,
                            running: s.running,
                            trial: s.trial,
                            version: s.version,
                            last: s.last,
                        }
                    }
                };
                reply.wire(req, &status);
            }
            ("POST", "/api/v1/ota") => {
                self.auth.require(req, Scope::Admin, 0)?;
                let u = self.updates.as_ref().ok_or_else(|| {
                    ApiError::new(409, "no_updates", "This build has no network updates")
                })?;
                let manifest = u
                    .install(&mut req.body_reader())
                    .map_err(|e| ApiError::new(422, "update_refused", e.to_string()))?;
                reply.wire(
                    req,
                    &OtaInstalled {
                        version: manifest.version,
                        restarting: true,
                    },
                );
                (u.installed)();
            }
            ("GET", "/api/v1/admin") => {
                self.auth.require(req, Scope::Admin, 0)?;
                reply.empty();
            }
            ("GET", "/api/v1/tokens") => {
                self.auth.require(req, Scope::Admin, 0)?;
                reply.wire(
                    req,
                    &TokenList {
                        tokens: self.auth.list(),
                    },
                );
            }
            ("POST", "/api/v1/tokens") => {
                let now = now()?;
                self.auth.require(req, Scope::Admin, now)?;
                let new: NewToken = req.decode()?;
                let (token, secret) = self.auth.create(&new.name, &new.scope, now)?;
                reply.wire_status(req, 201, &TokenCreated { token, secret });
            }
            ("DELETE", _) if req.rest("/api/v1/tokens").is_some_and(|p| p.len() == 1) => {
                self.auth.require(req, Scope::Admin, 0)?;
                let parts = req.rest("/api/v1/tokens").unwrap_or_default();
                if !self.auth.revoke(id(parts[0])?)? {
                    return Err(ApiError::not_found("No such token"));
                }
                reply.empty();
            }
            ("GET", "/api/v1/export") => {
                // Every issue, one JSON object per line: the backup.
                self.auth.require(req, Scope::Admin, 0)?;
                let tracker = self.tracker.lock().unwrap();
                let mut out = Vec::new();
                for issue in tracker.all() {
                    out.extend(wire::to_vec(Format::Json, issue).map_err(ApiError::from)?);
                    out.push(b'\n');
                }
                reply.bytes(200, "application/x-ndjson", &out);
            }
            _ => {}
        }
        Ok(())
    }

    fn issues(
        &self,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        parts: &[&str],
    ) -> Result<(), ApiError> {
        match (req.method, parts) {
            ("GET", []) => {
                let f = filter(req)?;
                reply.wire(req, &self.tracker.lock().unwrap().list(&f));
            }
            ("POST", []) => {
                let now = now()?;
                let caller = self.auth.require(req, Scope::Report, now)?;
                let new: NewIssue = req.decode()?;
                self.auth.spend(&caller, now)?;
                let filed = self.tracker.lock().unwrap().file(new, &caller.name, now)?;
                let status = if filed.deduped { 200 } else { 201 };
                reply.wire_status(req, status, &filed);
            }
            ("GET", [n]) => {
                let tracker = self.tracker.lock().unwrap();
                let issue = tracker
                    .get(id(n)?)
                    .ok_or_else(|| ApiError::not_found("No such issue"))?;
                reply.wire(req, issue);
            }
            ("PATCH", [n]) => {
                let now = now()?;
                let caller = self.auth.require(req, Scope::Triage, now)?;
                let patch: IssuePatch = req.decode()?;
                self.auth.spend(&caller, now)?;
                let issue = self
                    .tracker
                    .lock()
                    .unwrap()
                    .patch(id(n)?, patch, &caller.name, now)?;
                reply.wire(req, &issue);
            }
            ("POST", [n, "comments"]) => {
                let now = now()?;
                let caller = self.auth.require(req, Scope::Report, now)?;
                let new: NewComment = req.decode()?;
                self.auth.spend(&caller, now)?;
                let issue =
                    self.tracker
                        .lock()
                        .unwrap()
                        .comment(id(n)?, &new.body, &caller.name, now)?;
                reply.wire_status(req, 201, &issue);
            }
            _ => {}
        }
        Ok(())
    }
}

impl Service for App {
    fn streamed_body(&self, method: &str, path: &str) -> Option<usize> {
        (method == "POST" && path == "/api/v1/ota" && self.updates.is_some()).then_some(OTA_BODY)
    }

    fn handle(&self, req: &Request<'_>, reply: &mut Reply<'_>) {
        if let Err(e) = self.route(req, reply) {
            reply.fail(req, &e);
        }
    }

    fn schemas(&self) -> Vec<&'static Schema> {
        vec![
            Issue::SCHEMA,
            IssueList::SCHEMA,
            NewIssue::SCHEMA,
            Filed::SCHEMA,
            IssuePatch::SCHEMA,
            NewComment::SCHEMA,
            Whoami::SCHEMA,
            OtaStatus::SCHEMA,
            Imported::SCHEMA,
            OtaInstalled::SCHEMA,
            LabelList::SCHEMA,
            TokenList::SCHEMA,
            NewToken::SCHEMA,
            TokenCreated::SCHEMA,
        ]
    }

    fn checks(&self) -> Vec<Check> {
        let tracker = self.tracker.lock().unwrap();
        let (open, total) = tracker.counts();
        vec![
            match &tracker.read_only {
                Some(why) => {
                    Check::new("tracker.storage", Status::Fail, format!("Read-only: {why}"))
                        .runbook("storage")
                }
                None => Check::new(
                    "tracker.storage",
                    Status::Ok,
                    format!(
                        "{} KiB of journal since the last snapshot",
                        tracker.journal_bytes() / 1024
                    ),
                ),
            },
            Check::new(
                "tracker.issues",
                Status::Ok,
                format!("{open} open of {total}"),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use crate::build;
    use miniframework::kv::MemKv;
    use miniframework::{Reply, Request, Service};
    use serde_json::{json, Value};
    use std::sync::Arc;

    struct Client {
        app: crate::App,
        dir: std::path::PathBuf,
    }

    impl Drop for Client {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn client(name: &str) -> Client {
        let dir =
            std::env::temp_dir().join(format!("issue_tracker_api_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = build(&dir, Arc::new(MemKv::default()), "admin-pw", true).unwrap();
        Client { app, dir }
    }

    impl Client {
        fn call(&self, method: &str, uri: &str, auth: &str, body: Value) -> (u16, Value) {
            let mut headers = vec![
                ("Accept".to_string(), "application/json".to_string()),
                ("Content-Type".to_string(), "application/json".to_string()),
            ];
            if !auth.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {auth}")));
            }
            let body = if body.is_null() {
                Vec::new()
            } else {
                body.to_string().into_bytes()
            };
            let req = Request::new(method, uri, &headers, &body, false);
            let (mut out, mut spare) = (Vec::new(), Vec::new());
            let mut reply = Reply::new(&mut out, &mut spare, 1 << 20);
            self.app.handle(&req, &mut reply);
            let status = reply.status();
            let v = serde_json::from_slice(reply.body()).unwrap_or(Value::Null);
            (status, v)
        }

        /// A request with a raw body (an update bundle).
        fn raw(&self, method: &str, uri: &str, auth: &str, body: &[u8]) -> (u16, Value) {
            let headers = vec![
                ("Accept".to_string(), "application/json".to_string()),
                (
                    "Content-Type".to_string(),
                    "application/octet-stream".to_string(),
                ),
                ("Authorization".to_string(), format!("Bearer {auth}")),
            ];
            let req = Request::new(method, uri, &headers, body, false);
            let (mut out, mut spare) = (Vec::new(), Vec::new());
            let mut reply = Reply::new(&mut out, &mut spare, 1 << 20);
            self.app.handle(&req, &mut reply);
            let status = reply.status();
            (
                status,
                serde_json::from_slice(reply.body()).unwrap_or(Value::Null),
            )
        }

        fn token(&self, name: &str, scope: &str) -> String {
            let (status, v) = self.call(
                "POST",
                "/api/v1/tokens",
                "admin-pw",
                json!({"name": name, "scope": scope}),
            );
            assert_eq!(status, 201, "{v}");
            v["secret"].as_str().unwrap().to_string()
        }
    }

    #[test]
    fn a_reporter_files_and_a_repeat_dedups_and_reopens() {
        let c = client("dedup");
        let sre = c.token("sre-bot", "report");
        let new = json!({"title": "gamematcher.local crashed", "body": "tls_failed, allocation_failed",
            "labels": ["sre", "Board:gamematcher"], "priority": "p2", "fingerprint": "gamematcher.local|crash"});
        let (status, filed) = c.call("POST", "/api/v1/issues", &sre, new.clone());
        assert_eq!((status, filed["deduped"].clone()), (201, json!(false)));
        let id = filed["id"].as_u64().unwrap();
        let (status, again) = c.call("POST", "/api/v1/issues", &sre, new.clone());
        assert_eq!(
            (status, again["id"].as_u64(), again["count"].clone()),
            (200, Some(id), json!(2))
        );

        // A report token may not close it; triage may.
        let path = format!("/api/v1/issues/{id}");
        let close =
            json!({"state": "closed", "resolution": "stale", "comment": "Not seen for 30 days"});
        assert_eq!(c.call("PATCH", &path, &sre, close.clone()).0, 403);
        let triage = c.token("sre-closer", "triage");
        let (status, closed) = c.call("PATCH", &path, &triage, close);
        assert_eq!(
            (
                status,
                closed["state"].clone(),
                closed["resolution"].clone()
            ),
            (200, json!("closed"), json!("stale"))
        );

        let (_, back) = c.call("POST", "/api/v1/issues", &sre, new);
        assert_eq!(
            (
                back["reopened"].clone(),
                back["state"].clone(),
                back["count"].clone()
            ),
            (json!(true), json!("open"), json!(3))
        );
        let (_, issue) = c.call("GET", &path, "", Value::Null);
        assert_eq!(issue["labels"], json!(["board:gamematcher", "sre"]));
        let kinds: Vec<&str> = issue["comments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            ["occurrence", "event", "comment", "event", "occurrence"]
        );
    }

    #[test]
    fn wontfix_stays_closed_and_lists_filter() {
        let c = client("filter");
        let me = c.token("me", "triage");
        for (title, fp, label) in [("a", "x|1", "sre"), ("b", "", "chore"), ("c", "x|2", "sre")] {
            c.call(
                "POST",
                "/api/v1/issues",
                &me,
                json!({"title": title, "fingerprint": fp, "labels": [label]}),
            );
        }
        let (_, all) = c.call("GET", "/api/v1/issues?label=sre", "", Value::Null);
        assert_eq!(all["total"], 2);
        c.call(
            "PATCH",
            "/api/v1/issues/1",
            &me,
            json!({"state": "closed", "resolution": "wontfix"}),
        );
        let (_, again) = c.call(
            "POST",
            "/api/v1/issues",
            &me,
            json!({"title": "a", "fingerprint": "x|1"}),
        );
        assert_eq!(
            (again["reopened"].clone(), again["state"].clone()),
            (json!(false), json!("closed"))
        );
        let (_, open) = c.call("GET", "/api/v1/issues?label=sre", "", Value::Null);
        assert_eq!(open["total"], 1);
        let (_, by_fp) = c.call(
            "GET",
            "/api/v1/issues?state=all&fingerprint=x%7C1",
            "",
            Value::Null,
        );
        assert_eq!(by_fp["issues"][0]["id"], 1);
        let (_, closed) = c.call("GET", "/api/v1/shoji?state=closed", "", Value::Null);
        assert_eq!(closed["schema"], "shoji.ui/1");
        assert_eq!(closed["controls"].as_array().unwrap().len(), 1);
        assert_eq!(closed["controls"][0]["target"], "?id=1");
        let (_, detail) = c.call("GET", "/api/v1/shoji?id=1", "", Value::Null);
        assert!(detail["controls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["label"] == "Resolution" && c["value"] == "wontfix"));
        let (_, labels) = c.call("GET", "/api/v1/labels", "", Value::Null);
        assert_eq!(
            labels["labels"][1],
            json!({"label": "sre", "open": 1, "total": 2})
        );
    }

    #[test]
    fn auth_rules_and_bad_input() {
        let c = client("auth");
        assert_eq!(
            c.call("POST", "/api/v1/issues", "", json!({"title": "x"}))
                .0,
            401
        );
        assert_eq!(
            c.call("POST", "/api/v1/issues", "it_nope", json!({"title": "x"}))
                .0,
            401
        );
        assert_eq!(c.call("GET", "/api/v1/tokens", "", Value::Null).0, 401);
        let me = c.token("me", "report");
        assert_eq!(c.call("GET", "/api/v1/tokens", &me, Value::Null).0, 403);
        let (_, who) = c.call("GET", "/api/v1/whoami", &me, Value::Null);
        assert_eq!(who, json!({"name": "me", "scope": "report"}));
        let (_, who) = c.call("GET", "/api/v1/whoami", "admin-pw", Value::Null);
        assert_eq!(who["scope"], "admin");
        assert_eq!(c.call("GET", "/api/v1/whoami", "", Value::Null).0, 401);
        assert_eq!(
            c.call("POST", "/api/v1/issues", &me, json!({"title": ""}))
                .0,
            400
        );
        assert_eq!(
            c.call(
                "POST",
                "/api/v1/issues",
                &me,
                json!({"title": "x", "priority": "urgent"})
            )
            .0,
            400
        );
        assert_eq!(
            c.call(
                "POST",
                "/api/v1/issues",
                &me,
                json!({"title": "x", "labels": ["has space"]})
            )
            .0,
            400
        );
        let (_, list) = c.call("GET", "/api/v1/tokens", "admin-pw", Value::Null);
        assert!(!list.to_string().contains(&me), "secrets are never listed");
        let id = list["tokens"][0]["id"].as_u64().unwrap();
        assert_eq!(
            c.call(
                "DELETE",
                &format!("/api/v1/tokens/{id}"),
                "admin-pw",
                Value::Null
            )
            .0,
            204
        );
        assert_eq!(
            c.call("POST", "/api/v1/issues", &me, json!({"title": "x"}))
                .0,
            401,
            "revoked"
        );
    }

    #[test]
    fn an_admin_installs_a_signed_update_and_others_cannot() {
        use miniframework::ota::{bundle, public_key, sha256_hex, FileSlot, Manifest};
        let mut c = client("ota");
        let slot_dir = c.dir.join("ota");
        let installed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = installed.clone();
        c.app.updates = Some(crate::updates::Updates {
            app: "issue_tracker",
            marker: "ISSUE_TRACKER-BOARD:desktop:localhost;".into(),
            chip: "desktop",
            chip_id: None,
            keys: vec![public_key(&[5; 32])],
            max_size: 1 << 20,
            version: "0.1.0+test".into(),
            slot: Box::new(move || Box::new(FileSlot::new(slot_dir.clone()))),
            installed: Box::new(move || flag.store(true, std::sync::atomic::Ordering::SeqCst)),
            state: Box::new(|| (true, "desktop".into(), false)),
            last: Default::default(),
        });
        let (_, status) = c.call("GET", "/api/v1/ota", "", Value::Null);
        assert_eq!(
            (status["available"].clone(), status["version"].clone()),
            (json!(true), json!("0.1.0+test"))
        );
        let image = b"new firmware ISSUE_TRACKER-BOARD:desktop:localhost; end".to_vec();
        let manifest = Manifest {
            app: "issue_tracker".into(),
            board: "ISSUE_TRACKER-BOARD:desktop:localhost;".into(),
            chip: "desktop".into(),
            version: "0.2.0".into(),
            size: image.len() as u64,
            sha256: sha256_hex(&image),
        };
        let good = bundle(&manifest, &[5; 32], &image);
        let evil = bundle(&manifest, &[6; 32], &image);
        let me = c.token("triage-me", "triage");
        assert_eq!(
            c.raw("POST", "/api/v1/ota", &me, &good).0,
            403,
            "triage is not admin"
        );
        let (status, body) = c.raw("POST", "/api/v1/ota", "admin-pw", &evil);
        assert_eq!(status, 422);
        assert!(
            body["message"].as_str().unwrap().contains("not signed"),
            "{body}"
        );
        assert!(!installed.load(std::sync::atomic::Ordering::SeqCst));
        let (status, body) = c.raw("POST", "/api/v1/ota", "admin-pw", &good);
        assert_eq!((status, body["version"].clone()), (200, json!("0.2.0")));
        assert!(installed.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(std::fs::read(c.dir.join("ota/next.bin")).unwrap(), image);
        let (_, status) = c.call("GET", "/api/v1/ota", "", Value::Null);
        assert!(status["last"]
            .as_str()
            .unwrap()
            .starts_with("installed 0.2.0"));
    }

    #[test]
    fn an_export_imports_into_a_fresh_tracker_once() {
        let a = client("export");
        let me = a.token("me", "triage");
        for t in ["one", "two"] {
            a.call(
                "POST",
                "/api/v1/issues",
                &me,
                json!({"title": t, "fingerprint": t}),
            );
        }
        a.call(
            "PATCH",
            "/api/v1/issues/2",
            &me,
            json!({"state": "closed", "comment": "done"}),
        );
        let headers = vec![("Authorization".to_string(), "Bearer admin-pw".to_string())];
        let req = Request::new("GET", "/api/v1/export", &headers, &[], false);
        let (mut out, mut spare) = (Vec::new(), Vec::new());
        let mut reply = Reply::new(&mut out, &mut spare, 1 << 20);
        a.app.handle(&req, &mut reply);
        let export = reply.body().to_vec();
        let b = client("import");
        let (status, done) = b.raw("POST", "/api/v1/import", "admin-pw", &export);
        assert_eq!((status, done), (200, json!({"added": 2, "skipped": 0})));
        let (_, again) = b.raw("POST", "/api/v1/import", "admin-pw", &export);
        assert_eq!(again, json!({"added": 0, "skipped": 2}));
        let (_, two) = b.call("GET", "/api/v1/issues/2", "", Value::Null);
        assert_eq!(
            (
                two["state"].clone(),
                two["comments"].as_array().unwrap().len()
            ),
            (json!("closed"), 2)
        );
        let (_, three) = b.call(
            "POST",
            "/api/v1/issues",
            "admin-pw",
            json!({"title": "new"}),
        );
        assert_eq!(three["id"], 3, "ids continue after the imported ones");
        assert_eq!(
            b.raw("POST", "/api/v1/import", &me, &export).0,
            401,
            "another tracker's token"
        );
    }

    #[test]
    fn issues_survive_a_restart() {
        let dir =
            std::env::temp_dir().join(format!("issue_tracker_restart_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let kv = Arc::new(MemKv::default());
        {
            let c = Client {
                app: build(&dir, kv.clone(), "admin-pw", true).unwrap(),
                dir: std::env::temp_dir().join("unused-issue-tracker"),
            };
            c.call(
                "POST",
                "/api/v1/issues",
                "admin-pw",
                json!({"title": "kept"}),
            );
        }
        let c = Client {
            app: build(&dir, kv, "admin-pw", true).unwrap(),
            dir,
        };
        let (_, issue) = c.call("GET", "/api/v1/issues/1", "", Value::Null);
        assert_eq!(issue["title"], "kept");
        assert_eq!(issue["reporter"], "admin");
    }
}
