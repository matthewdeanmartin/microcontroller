use super::*;
#[path = "activity_report.rs"]
pub(super) mod activity_report;
use base64::{Engine, engine::general_purpose::STANDARD};
#[derive(Default)]
pub(super) struct Town {
    report: Option<Value>,
    feed: Vec<Value>,
    route: String,
    unread: u64,
    profile: Value,
    compose: bool,
    body: String,
    parent: String,
    visibility: String,
    confirm: bool,
    texture: Option<TextureHandle>,
    preview: Vec<u8>,
    boost: String,
}
pub(super) fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = None;
    for c in s.chars() {
        match c {
            '<' => tag = Some(String::new()),
            '>' => {
                if let Some(t) = tag.take() {
                    if t.starts_with("br") || t == "/p" {
                        out.push('\n');
                    }
                } else {
                    out.push(c)
                }
            }
            _ => {
                if let Some(t) = tag.as_mut() {
                    t.push(c)
                } else {
                    out.push(c)
                }
            }
        }
    }
    out.trim()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
const HOME: &str = "/api/v1/timelines/home";
const PUBLIC: &str = "/api/v1/timelines/public";
const NOTES: &str = "/api/v1/notifications";
fn status(v: &Value) -> &Value {
    let v = if v.get("status").is_some() {
        &v["status"]
    } else {
        v
    };
    if v["reblog"].is_object() {
        &v["reblog"]
    } else {
        v
    }
}
fn sample() -> Vec<Value> {
    ["The greenhouse is back above 18°C. Seedlings are looking good!","The new household desktop is alive. Who wants to try the mail app?","Meteor shower tonight. Best view from the back garden after 10.","I put the weekend pictures in the shared album."].iter().enumerate().map(|(i,s)|json!({"id":i.to_string(),"account":{"id":i.to_string(),"acct":(["garden","matt","almanac","sam"][i])},"content":s,"visibility":"public","created_at":"2026-12-20T07:30:00Z","favourites_count":i,"reblogs_count":0,"replies_count":2})).collect()
}
impl Town {
    pub fn dirty(&self) -> bool {
        self.compose && !self.body.is_empty()
    }
    pub fn start(&mut self, l: &mut Link) {
        if l.preview {
            self.feed = sample();
            self.route = HOME.into();
            self.unread = 3;
            l.status = "Offline sample · household timeline".into();
        } else {
            Self::load(l, HOME.into(), None, Value::Null);
        }
    }
    fn load(l: &mut Link, route: String, older: Option<String>, account: Value) {
        let more = older.is_some();
        let cursor = older.map_or(String::new(), |v| format!("&max_id={}", enc(&v)));
        l.run("Read timeline", move |a| {
            let data = a.get(&format!("{route}?limit=15{cursor}"))?;
            let unread = a.get("/api/v1/notifications/unread_count")?;
            Ok(json!({
                "route":route,
                "items":data,
                "more":more,
                "profile":account,
                "unread":unread["count"]
            }))
        });
    }
    pub fn receive(&mut self, l: &mut Link, tag: &str, v: Value) -> Result<()> {
        match tag {
            "Activity report" => self.report = Some(v),
            "Read timeline" => {
                self.report = None;
                if !v["items"].is_array() {
                    return Err("Invalid timeline".into());
                }
                self.route = txt(&v, "route").into();
                self.profile = v["profile"].clone();
                self.unread = v["unread"].as_u64().unwrap_or_default();
                if v["more"] != true {
                    self.feed.clear();
                }
                self.feed.extend_from_slice(items(&v["items"]));
                l.status = format!(
                    "{} entries   ·   {} unread notifications",
                    self.feed.len(),
                    self.unread
                );
            }
            "Thread" => {
                self.feed = items(&v).to_vec();
                self.route.clear();
                self.profile = Value::Null;
            }
            "Publish" => {
                self.compose = false;
                self.body.clear();
                self.parent.clear();
                self.start(l);
            }
            "Mark read" => {
                self.unread = 0;
            }
            "Preview" => {
                self.preview = STANDARD.decode(v.as_str().unwrap_or(""))?;
            }
            _ => {
                let s = status(&v);
                for entry in &mut self.feed {
                    if txt(status(entry), "id") == txt(s, "id") {
                        let target = if entry.get("status").is_some() {
                            &mut entry["status"]
                        } else {
                            entry
                        };
                        if target["reblog"].is_object() {
                            target["reblog"] = s.clone();
                        } else {
                            *target = s.clone();
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn reaction(l: &mut Link, id: &str, action: &str) {
        let path = format!("/api/v1/statuses/{}/{}", enc(id), action);
        l.run("Update post", move |a| a.post(&path, json!({})));
    }
    fn editor(&mut self, ui: &mut Ui, l: &mut Link) {
        section(
            ui,
            if self.parent.is_empty() {
                "New post"
            } else {
                "Reply"
            },
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Audience");
            for (k, t) in [
                ("public", "Public"),
                ("unlisted", "Unlisted"),
                ("private", "Followers"),
                ("direct", "Mentioned only"),
            ] {
                if ui
                    .selectable_value(&mut self.visibility, k.to_owned(), t)
                    .changed()
                {
                    self.confirm = false;
                }
            }
        });
        if ui
            .add(
                TextEdit::multiline(&mut self.body)
                    .desired_width(f32::INFINITY)
                    .desired_rows(8)
                    .hint_text("What’s happening?"),
            )
            .changed()
        {
            self.confirm = false;
        }
        ui.horizontal(|ui| {
            if button(
                ui,
                if self.confirm {
                    "Confirm post"
                } else {
                    "Publish…"
                },
                !self.body.trim().is_empty() && !l.preview,
            )
            .clicked()
            {
                if self.confirm {
                    let mut body = json!({"status":self.body,"visibility":self.visibility});
                    if !self.parent.is_empty() {
                        body["in_reply_to_id"] = json!(self.parent);
                    }
                    self.confirm = false;
                    l.run("Publish", move |a| a.post("/api/v1/statuses", body));
                } else {
                    self.confirm = true;
                }
            }
            if click(ui, "Discard") {
                self.compose = false;
                self.confirm = false;
                self.body.clear();
                self.parent.clear();
            }
            ui.label(format!(
                "{} characters   ·   Mastomini allows 140, counting links separately",
                self.body.chars().count()
            ));
        });
    }
    pub fn ui(&mut self, ui: &mut Ui, l: &mut Link) {
        if let Some(report) = &self.report {
            section(ui, "Local activity report");
            ui.label(format!(
                "Last {} hours · {} headlines · {} replies · {} identified incidents",
                report["hours"],
                report["headlines"],
                report["replies"],
                report["identified_incidents"]
            ));
            ui.label("Counts reflect visible posts. Only recognizable SRE text contributes incident details. Times are rounded to the hour.");
            if report["boundary_reached"] != true {
                ui.label(
                    "Partial window. The time boundary was not reached or a timestamp was missing.",
                );
            }
            let mut back = false;
            ui.horizontal(|ui| {
                back = click(ui, "Back to profile");
                if click(ui, "Save reviewed JSON…")
                    && let Some(p) = rfd::FileDialog::new()
                        .set_file_name("activity.json")
                        .save_file()
                {
                    l.status = match std::fs::write(p, serde_json::to_vec_pretty(report).unwrap()) {
                        Ok(()) => "Report saved locally".into(),
                        Err(e) => e.to_string(),
                    };
                }
            });
            ScrollArea::vertical().show(ui, |ui| {
                activity_report::review(ui, report);
                ui.collapsing("Review JSON", |ui| {
                    ui.monospace(serde_json::to_string_pretty(report).unwrap());
                });
            });
            if back {
                self.report = None;
            }
            return;
        }
        if !self.preview.is_empty() {
            match instruments::decode(&self.preview) {
                Ok(image) => {
                    self.texture = Some(ui.ctx().load_texture("post", image, Default::default()))
                }
                Err(e) => l.status = e.to_string(),
            }
            self.preview.clear();
        }
        if let Some(t) = &self.texture {
            if click(ui, "Back to timeline") {
                self.texture = None;
            } else {
                ui.add(egui::Image::new(t).max_size(ui.available_size()));
            }
            return;
        }
        if self.compose {
            self.editor(ui, l);
            return;
        }
        if !self.boost.is_empty() {
            section(ui, "Boost this post to your followers?");
            if click(ui, "Boost") {
                Self::reaction(l, &self.boost, "reblog");
                self.boost.clear();
            }
            if click(ui, "Cancel") {
                self.boost.clear();
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (path, label) in [
                (HOME, "Home".into()),
                (PUBLIC, "Local".into()),
                (NOTES, format!("Notifications ({})", self.unread)),
            ] {
                if ui.selectable_label(self.route == path, label).clicked() {
                    Self::load(l, path.into(), None, Value::Null);
                }
            }
            if click(ui, "New post…") {
                self.compose = true;
                self.visibility = "unlisted".into();
            }
            if !self.route.is_empty() && click(ui, "Refresh") {
                Self::load(l, self.route.clone(), None, self.profile.clone());
            }
            if self.route == NOTES
                && let Some(n) = self.feed.first()
                && click(ui, "Mark read")
            {
                let id = txt(n, "id").to_owned();
                l.run("Mark read", move |a| {
                    a.post(
                        "/api/v1/markers",
                        json!({"notifications":{"last_read_id":id}}),
                    )
                });
            }
        });
        ui.separator();
        let tint = if fusuma::era(ui.ctx()).is_some_and(Era::dos) {
            Color32::from_gray(225)
        } else {
            WHITE
        };
        Frame::new()
            .fill(tint)
            .inner_margin(9)
            .stroke(Stroke::new(1_f32, Color32::DARK_GRAY))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt(("feed", &self.route))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if !self.profile.is_null() {
                            section(
                                ui,
                                format!(
                                    "@{}    •    {} followers",
                                    txt(&self.profile, "acct"),
                                    self.profile["followers_count"]
                                ),
                            );
                            ui.label(plain(txt(&self.profile, "note")));
                            if !l.preview && !txt(&self.profile, "acct").contains('@') {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Local activity report");
                                    for (span, label) in [(24, "24 hours"), (168, "7 days")] {
                                        if click(ui, label) {
                                            let id = txt(&self.profile, "id").to_owned();
                                            l.run("Activity report", move |a| {
                                                activity_report::fetch(a, &id, span)
                                            });
                                        }
                                    }
                                });
                            }
                        }
                        if self.route.is_empty() {
                            section(ui, "Conversation");
                        }
                        if self.feed.is_empty() {
                            ui.label("No posts here yet.");
                        }
                        for entry in &self.feed {
                            let s = status(entry);
                            let id = txt(s, "id");
                            if entry.get("type").is_some() {
                                ui.strong(format!(
                                    "{}   ·   @{}",
                                    txt(entry, "type"),
                                    txt(&entry["account"], "acct")
                                ));
                            }
                            if entry["reblog"].is_object() {
                                ui.small(format!("Boosted by @{}", txt(&entry["account"], "acct")));
                            }
                            let account = if s.is_null() {
                                &entry["account"]
                            } else {
                                &s["account"]
                            };
                            let handle = txt(account, "acct");
                            ui.horizontal_wrapped(|ui| {
                                if button(ui, &format!("@{handle}"), !handle.is_empty()).clicked() {
                                    Self::load(
                                        l,
                                        format!(
                                            "/api/v1/accounts/{}/statuses",
                                            enc(txt(account, "id"))
                                        ),
                                        None,
                                        account.clone(),
                                    );
                                }
                                ui.monospace(txt(s, "created_at"));
                                ui.label(txt(s, "visibility"));
                            });
                            if id.is_empty() {
                                ui.separator();
                                continue;
                            }
                            let warning = txt(s, "spoiler_text");
                            if warning.is_empty() {
                                ui.label(plain(txt(s, "content")));
                            } else {
                                ui.push_id(id, |ui| {
                                    ui.collapsing(warning, |ui| {
                                        ui.label(plain(txt(s, "content")));
                                    });
                                });
                            }
                            ui.horizontal_wrapped(|ui| {
                                if click(ui, "Reply") {
                                    self.parent = id.to_owned();
                                    self.body = format!("@{handle} ");
                                    self.visibility = txt(s, "visibility").into();
                                    self.compose = true;
                                }
                                if click(ui, &format!("Thread  {}", s["replies_count"])) {
                                    let selected = s.clone();
                                    let path = format!("/api/v1/statuses/{}/context", enc(id));
                                    l.run("Thread", move |a| {
                                        let context = a.get(&path)?;
                                        let mut v = items(&context["ancestors"]).to_vec();
                                        v.push(selected);
                                        v.extend_from_slice(items(&context["descendants"]));
                                        Ok(Value::Array(v))
                                    });
                                }
                                let fav = s["favourited"] == true;
                                if click(
                                    ui,
                                    &format!(
                                        "{}  {}",
                                        if fav { "Unfavourite" } else { "Favourite" },
                                        s["favourites_count"]
                                    ),
                                ) {
                                    Self::reaction(
                                        l,
                                        id,
                                        if fav { "unfavourite" } else { "favourite" },
                                    );
                                }
                                if matches!(txt(s, "visibility"), "public" | "unlisted") {
                                    let shared = s["reblogged"] == true;
                                    if click(
                                        ui,
                                        &format!(
                                            "{}  {}",
                                            if shared { "Undo boost" } else { "Boost…" },
                                            s["reblogs_count"]
                                        ),
                                    ) {
                                        if shared {
                                            Self::reaction(l, id, "unreblog");
                                        } else {
                                            self.boost = id.to_owned();
                                        }
                                    }
                                }
                                for m in items(&s["media_attachments"]) {
                                    if m["type"] == "image"
                                        && !txt(m, "preview_url").is_empty()
                                        && click(ui, "View image")
                                    {
                                        let url = txt(m, "preview_url").to_string();
                                        l.run("Preview", move |a| {
                                            Ok(json!(STANDARD.encode(a.bytes(
                                                reqwest::Method::GET,
                                                &url,
                                                None,
                                                4 * 1024 * 1024
                                            )?)))
                                        });
                                    }
                                }
                            });
                            ui.separator();
                        }
                        if !self.route.is_empty()
                            && let Some(last) = self.feed.last()
                            && click(ui, "Older…")
                        {
                            Self::load(
                                l,
                                self.route.clone(),
                                Some(txt(last, "id").into()),
                                self.profile.clone(),
                            );
                        }
                    });
            });
    }
}
#[test]
fn local_posts_are_inert() {
    assert_eq!(plain("<p>A &amp; B<br/>2 &lt; 3</p>"), "A & B\n2 < 3");
}
