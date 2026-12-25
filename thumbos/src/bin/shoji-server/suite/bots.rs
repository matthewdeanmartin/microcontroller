use super::*;
#[path = "aquarium.rs"]
mod aquarium;
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct Bots {
    bots: Vec<Value>,
    activity: Vec<Value>,
    insight: Value,
    id: String,
    search: String,
    filter: usize,
    tab: usize,
    changes: BTreeMap<String, String>,
    find: String,
    confirm: Option<&'static str>,
    sort: usize,
    events: String,
}
fn stamp(ms: &Value) -> String {
    time::OffsetDateTime::from_unix_timestamp(ms.as_i64().unwrap_or(0) / 1000)
        .map(|d| format!("{} {:02}:{:02} UTC", d.date(), d.hour(), d.minute()))
        .unwrap_or_default()
}
fn yes(b: &Value, k: &str) -> bool {
    b[k] == true
}
fn attention(b: &Value) -> bool {
    !yes(b, "ready")
        || yes(b, "retrying")
        || b["last_run"]["ok"] == false
        || b["last_check"]["ok"] == false
        || !txt(b, "profile_error").is_empty()
}
fn state(b: &Value) -> &'static str {
    if yes(b, "running") {
        "Running"
    } else if yes(b, "queued") {
        "Queued"
    } else if yes(b, "retrying") {
        "Retrying"
    } else if !yes(b, "ready") {
        "Setup"
    } else if !yes(b, "enabled") {
        "Paused"
    } else if attention(b) {
        "Review"
    } else {
        "Ready"
    }
}
fn setting<'a>(b: &'a Value, key: &str) -> &'a str {
    items(&b["settings"])
        .iter()
        .find(|s| txt(s, "key") == key)
        .map_or("", |s| txt(s, "value"))
}
fn visible(b: &Value, s: &Value, changes: &BTreeMap<String, String>) -> bool {
    let cond = &s["shown_when"];
    let key = txt(cond, "key");
    key.is_empty()
        || items(&cond["values"]).iter().any(|v| {
            v == changes
                .get(key)
                .map_or_else(|| setting(b, key), String::as_str)
        })
}
fn patch(b: &Value, changes: &BTreeMap<String, String>) -> Value {
    let mut fields = json!({});
    for s in items(&b["settings"]) {
        let key = txt(s, "key");
        if txt(s, "kind") != "secret"
            && let Some(value) = changes.get(key)
            && value != txt(s, "value")
        {
            fields[key] = json!(value);
        }
    }
    json!({"settings":fields})
}
fn sample() -> Value {
    let mut bots = vec![];
    for (i, (name, schedule)) in [
        ("Almanac", "07:00 daily"),
        ("Book Club", "Fridays at 16:00"),
        ("Garden Watch", "Every 30 min"),
        ("House Reporter", "08:00, 20:00"),
        ("Kitchen Radio", "Manual"),
        ("Night Owl", "23:00 daily"),
        ("Weather Desk", "Every 2 hours"),
    ]
    .iter()
    .enumerate()
    {
        bots.push(json!({"id":name.replace(' ',"-").to_lowercase(),"name":name,"description":"Publishes a short update for the household timeline.","enabled":i!=4,"ready":true,"running":i==3,"uses_llm":true,"schedule":schedule,"next_run_at":"2026-12-21T07:00:00Z","runs":32,"failures":if i==2{1}else{0},"last_run":{"ok":i!=2,"summary":if i==2{"Sensor timed out"}else{"Posted a household update"},"finished_at":"2026-12-20T07:00:00Z"},"settings":[{"key":"times","kind":"times","label":"Posting times","value":"07:00","help":"Local times, separated by commas."},{"key":"persona","kind":"long_text","label":"Personality","value":"Be warm and concise. Start with a seasonal observation."}]}));
    }
    json!(bots)
}
impl Bots {
    pub fn dirty(&self) -> bool {
        !self.changes.is_empty() || self.confirm.is_some()
    }
    pub fn start(&mut self, l: &mut Link) {
        if l.preview {
            self.inventory(sample());
            l.status = "Sample roster · controls disconnected".into();
        } else {
            l.run("Refresh roster", |a| a.get("/api/v1/bots"));
        }
    }
    fn inventory(&mut self, v: Value) {
        self.bots = items(&v).to_vec();
        if !self.bots.iter().any(|b| txt(b, "id") == self.id) {
            self.id = self.bots.first().map_or("", |b| txt(b, "id")).into();
        }
    }
    pub fn receive(&mut self, l: &mut Link, tag: &str, v: Value) -> Result<()> {
        match tag {
            "Refresh roster" => {
                if !v.is_array() {
                    return Err("Expected a bot roster.".into());
                }
                self.inventory(v);
                l.status = format!(
                    "{} bots  ·  select a bot to view settings or recent activity",
                    self.bots.len()
                );
            }
            "Incidents" | "Tank preview" | "Maintenance" => {
                self.insight = v;
                self.tab = 3;
            }
            "Activity" => self.activity = items(&v).to_vec(),
            _ => {
                let b = self
                    .bots
                    .iter_mut()
                    .find(|b| txt(b, "id") == txt(&v, "id"))
                    .ok_or("Refresh the roster before continuing.")?;
                *b = v;
                self.changes.clear();
                l.status = format!("{}  ·  {}  ·  {}", txt(b, "name"), tag, state(b));
            }
        }
        Ok(())
    }
    fn matches(&self, b: &Value) -> bool {
        let q = self.search.trim().to_lowercase();
        (q.is_empty()
            || ["id", "name", "description", "schedule", "instance"]
                .iter()
                .any(|k| txt(b, k).to_lowercase().contains(&q)))
            && match self.filter {
                1 => attention(b),
                2 => yes(b, "enabled"),
                3 => !yes(b, "enabled"),
                4 => yes(b, "running") || yes(b, "queued"),
                5 => yes(b, "uses_llm"),
                _ => true,
            }
    }
    pub fn ui(&mut self, ui: &mut Ui, l: &mut Link) {
        let count = self.bots.len();
        let review = self.bots.iter().filter(|b| attention(b)).count();
        let active = self.bots.iter().filter(|b| yes(b, "enabled")).count();
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Refresh roster", !self.dirty()).clicked() {
                self.start(l);
            }
            for (i, title) in [
                format!("All {count}"),
                format!("Review {review}"),
                format!("Enabled {active}"),
                format!("Paused {}", count - active),
                "Busy".into(),
                "LLM".into(),
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.filter, i, title);
            }
        });
        ui.separator();
        let w = (ui.available_width() * 0.35).max(265.);
        let r = ui.available_rect_before_wrap();
        ui.scope_builder(
            UiBuilder::new().max_rect(r.with_max_x(r.left() + w)),
            |ui| {
                edit(ui, &mut self.search, "Find by name, schedule, host…");
                ui.horizontal(|ui| {
                    ui.label("Sort");
                    for (i, t) in ["Name", "Review", "Next run"].iter().enumerate() {
                        ui.selectable_value(&mut self.sort, i, *t);
                    }
                });
                let mut list = self
                    .bots
                    .iter()
                    .filter(|b| self.matches(b))
                    .collect::<Vec<_>>();
                list.sort_by_cached_key(|b| {
                    (
                        self.sort == 1 && !attention(b),
                        self.sort == 2 && txt(b, "next_run_at").is_empty(),
                        if self.sort == 2 {
                            txt(b, "next_run_at").to_owned()
                        } else {
                            String::new()
                        },
                        txt(b, "name").to_lowercase(),
                    )
                });
                let locked = self.dirty();
                let mut select = if !locked && !list.iter().any(|b| txt(b, "id") == self.id) {
                    Some(list.first().map_or("", |b| txt(b, "id")).to_owned())
                } else {
                    None
                };
                ScrollArea::vertical().id_salt("roster").show(ui, |ui| {
                    if list.is_empty() {
                        ui.label("No matching bots.");
                    }
                    for b in list {
                        let id = txt(b, "id");
                        let info = format!("{}   ·   {}", state(b), txt(b, "schedule"));
                        if row(
                            ui,
                            txt(b, "name"),
                            &info,
                            id == self.id,
                            if attention(b) {
                                RED
                            } else if yes(b, "enabled") {
                                GREEN
                            } else {
                                Color32::GRAY
                            },
                            Some("fleet"),
                        )
                        .clicked()
                        {
                            select = Some(id.to_owned());
                        }
                    }
                });
                if let Some(id) = select
                    && id != self.id
                {
                    if locked {
                        l.status =
                            "Apply or discard the current edits before switching bots.".into();
                    } else {
                        self.id = id;
                        self.tab = 0;
                        self.insight = Value::Null;
                        self.find.clear();
                    }
                }
            },
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(r.with_min_x(r.left() + w + 14.)),
            |ui| self.detail(ui, l),
        );
    }
    fn insights(&self, ui: &mut Ui, l: &mut Link) {
        if self.id == "fishtank" {
            ui.label("Next unpublished day · choose Residents in Settings to apply.");
            for f in items(&self.insight["frames"]) {
                ui.strong(format!("{} residents", f["residents"]));
                aquarium::show(ui, txt(f, "frame"));
                ui.separator();
            }
            ui.label("Hover over a resident or trail to identify it.");
        } else {
            let state = &self.insight["incidents"];
            for row in items(&state["recent"]) {
                field(ui, &stamp(&row[0]), row[1].as_str().unwrap_or_default());
            }
            ui.separator();
            ui.label(
                "Maintenance silences incident posts only. Checks and direct notices continue.",
            );
            for board in items(&self.insight["boards"]) {
                let host = txt(board, "host").to_owned();
                let g = &state["boards"][&host];
                let muted = g["maintenance"].as_u64().unwrap_or(0)
                    > time::OffsetDateTime::now_utc().unix_timestamp() as u64 * 1000;
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&host);
                    let reason = state["reasons"][&host]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("{} misses", g["misses"].as_u64().unwrap_or(0)));
                    ui.label(format!("{} · {reason}", txt(board, "status")));
                    if click(
                        ui,
                        if muted {
                            "End maintenance"
                        } else {
                            "Mute 1 hour"
                        },
                    ) {
                        l.run("Maintenance", move |a| {
                            a.post(
                                "/api/v1/bots/sre/maintenance",
                                json!({"host":host,"minutes":if muted{0}else{60}}),
                            )?;
                            a.get("/api/v1/bots/sre/overview")
                        });
                    }
                });
                if muted {
                    field(ui, "Muted until", stamp(&g["maintenance"]));
                }
                if board["boot_ms"].is_number() {
                    field(ui, "Estimated boot", stamp(&board["boot_ms"]));
                }
            }
            for e in items(&self.insight["events"]).iter().rev() {
                ui.separator();
                ui.strong(format!(
                    "{} · {} · {}",
                    stamp(&e["at_ms"]),
                    txt(e, "host"),
                    txt(e, "status")
                ));
                ui.label(txt(e, "detail"));
                if e["last_ok_ms"].is_number() {
                    field(ui, "Last success", stamp(&e["last_ok_ms"]));
                }
            }
        }
    }
    fn detail(&mut self, ui: &mut Ui, l: &mut Link) {
        let Some(b) = self.bots.iter().find(|b| txt(b, "id") == self.id).cloned() else {
            return;
        };
        section(ui, format!("{}    /    {}", txt(&b, "name"), state(&b)));
        ui.horizontal(|ui| {
            for (i, label) in ["Overview", "Settings", "Activity"].iter().enumerate() {
                if ui.selectable_value(&mut self.tab, i, *label).clicked() && i == 2 {
                    l.run("Activity", |a| a.get("/api/v1/activity?limit=200"));
                }
            }
            if !l.preview {
                if self.id == "sre" && ui.selectable_label(self.tab == 3, "Incidents").clicked() {
                    l.run("Incidents", |a| a.get("/api/v1/bots/sre/overview"));
                }
                if self.id == "fishtank" && ui.selectable_label(self.tab == 3, "Preview").clicked()
                {
                    l.run("Tank preview", |a| a.get("/api/v1/bots/fishtank/preview"));
                }
            }
            ui.monospace(&self.id);
        });
        if let Some(action) = self.confirm {
            ui.separator();
            ui.strong(format!("{action}  ·  {}?", txt(&b, "name")));
            if matches!(action, "Run now" | "Reopen this choice") {
                ui.label("This can publish a post or trigger the bot’s usual actions.");
            }
            if action == "Check model" {
                ui.label("This may use a paid model request.");
            }
            ui.horizontal(|ui| {
                if button(ui, "Confirm", !l.preview).clicked() {
                    self.execute(l, &b, action);
                    self.confirm = None;
                }
                if click(ui, "Cancel") {
                    self.confirm = None;
                }
            });
            if action == "Apply changes" {
                ScrollArea::vertical().show(ui, |ui| {
                    for (key, v) in &self.changes {
                        ui.strong(key);
                        ui.label(format!("Before   {}", setting(&b, key)));
                        ui.label(format!("After      {v}"));
                    }
                });
            }
            return;
        }
        match self.tab {
            1 => self.settings(ui, &b),
            3 => {
                ScrollArea::vertical()
                    .id_salt("bot-insight")
                    .show(ui, |ui| self.insights(ui, l));
            }
            2 => {
                edit(ui, &mut self.events, "Filter recent activity…");
                ScrollArea::vertical().id_salt("events").show(ui, |ui| {
                    let mut n = 0;
                    for e in self.activity.iter().filter(|e| {
                        txt(e, "bot") == self.id
                            && txt(e, "text")
                                .to_lowercase()
                                .contains(&self.events.to_lowercase())
                    }) {
                        n += 1;
                        ui.monospace(format!("{}  {}", txt(e, "at"), txt(e, "level")));
                        ui.label(txt(e, "text"));
                        ui.separator();
                    }
                    if n == 0 {
                        ui.label(
                            "No matching events in recent activity. Click Activity to reload.",
                        );
                    }
                });
            }
            _ => {
                ui.horizontal_wrapped(|ui| {
                    if yes(&b, "paused_ballot")
                        && button(
                            ui,
                            "Reopen this choice",
                            !self.dirty() && !yes(&b, "running") && !yes(&b, "queued"),
                        )
                        .clicked()
                    {
                        self.confirm = Some("Reopen this choice");
                    }
                    for action in [
                        if yes(&b, "enabled") {
                            "Pause"
                        } else {
                            "Enable"
                        },
                        "Check",
                        "Check model",
                        "Run now",
                    ] {
                        if action == "Check model" && !yes(&b, "uses_llm") {
                            continue;
                        }
                        let ok = !self.dirty()
                            && (matches!(action, "Pause" | "Enable")
                                || (!yes(&b, "running") && !yes(&b, "queued")));
                        if button(ui, action, ok).clicked() {
                            self.confirm = Some(action);
                        }
                    }
                });
                ScrollArea::vertical()
                    .id_salt(("bot", &self.id))
                    .show(ui, |ui| {
                        ui.label(txt(&b, "description"));
                        ui.separator();
                        for (k, label) in [
                            ("schedule", "Schedule"),
                            ("next_run_at", "Next run"),
                            ("instance", "Instance"),
                            ("profile_error", "Profile error"),
                        ] {
                            if !txt(&b, k).is_empty() {
                                field(ui, label, txt(&b, k));
                            }
                        }
                        field(
                            ui,
                            "Run history",
                            format!("{} runs   /   {} failures", b["runs"], b["failures"]),
                        );
                        for (key, t) in [("last_run", "Last run"), ("last_check", "Last check")] {
                            let rec = &b[key];
                            if rec.is_null() {
                                continue;
                            }
                            section(
                                ui,
                                format!(
                                    "{t}   ·   {}",
                                    if yes(rec, "ok") { "OK" } else { "Failed" }
                                ),
                            );
                            ui.monospace(txt(rec, "finished_at"));
                            ui.label(txt(rec, "summary"));
                        }
                    });
            }
        }
    }
    fn execute(&self, l: &mut Link, b: &Value, action: &'static str) {
        let path = format!("/api/v1/bots/{}", enc(&self.id));
        let data = patch(b, &self.changes);
        let before = b.clone();
        l.run(action, move |a| match action {
            "Pause" | "Enable" => a.send(
                reqwest::Method::PATCH,
                &path,
                json!({"enabled":action=="Enable"}),
            ),
            "Apply changes" => {
                let current = a.get(&path)?;
                if items(&before["settings"]).iter().any(|s| {
                    let k = txt(s, "key");
                    data["settings"].get(k).is_some() && setting(&current, k) != txt(s, "value")
                }) {
                    return Err(
                        "Settings changed on the server. Review your edits, discard and refresh."
                            .into(),
                    );
                }
                a.send(reqwest::Method::PATCH, &path, data)
            }
            _ => a.post(
                &format!(
                    "{path}/{}",
                    match action {
                        "Check" => "check",
                        "Check model" => "check-model",
                        "Reopen this choice" => "reopen",
                        _ => "run",
                    }
                ),
                json!({}),
            ),
        });
    }
    fn settings(&mut self, ui: &mut Ui, b: &Value) {
        ui.horizontal(|ui| {
            if button(
                ui,
                &format!("Review changes ({})", self.changes.len()),
                !self.changes.is_empty(),
            )
            .clicked()
            {
                self.confirm = Some("Apply changes");
            }
            if button(ui, "Discard", !self.changes.is_empty()).clicked() {
                self.changes.clear();
            }
        });
        edit(
            ui,
            &mut self.find,
            "Find a setting, e.g. personality or schedule",
        );
        let q = self.find.trim().to_lowercase();
        ScrollArea::vertical()
            .id_salt(("settings", &self.id))
            .show(ui, |ui| {
                let mut group = "";
                for s in items(&b["settings"]) {
                    let key = txt(s, "key");
                    if !visible(b, s, &self.changes)
                        || !["label", "key", "group", "help"]
                            .iter()
                            .any(|k| txt(s, k).to_lowercase().contains(&q))
                    {
                        continue;
                    }
                    if group != txt(s, "group") {
                        group = txt(s, "group");
                        if !group.is_empty() {
                            section(ui, group);
                        }
                    }
                    ui.push_id(key, |ui| {
                        let old = txt(s, "value");
                        let mut value =
                            self.changes.get(key).map_or(old, String::as_str).to_owned();
                        ui.strong(txt(s, "label"));
                        match txt(s, "kind") {
                            "secret" => {
                                ui.label(if yes(s, "set") {
                                    "Key configured • manage on the website"
                                } else {
                                    "No key • configure on the website"
                                });
                                return;
                            }
                            "toggle" => {
                                let mut on = value == "yes";
                                if ui.checkbox(&mut on, "Enabled").changed() {
                                    value = if on { "yes" } else { "no" }.into();
                                }
                            }
                            "choice" | "zone" => {
                                let opts = items(&s["options"]);
                                let label = opts
                                    .iter()
                                    .find(|o| o[0] == value)
                                    .and_then(|o| o[1].as_str())
                                    .unwrap_or(&value);
                                ComboBox::from_id_salt(key).selected_text(label).show_ui(
                                    ui,
                                    |ui| {
                                        for o in opts {
                                            ui.selectable_value(
                                                &mut value,
                                                o[0].as_str().unwrap_or_default().into(),
                                                o[1].as_str().unwrap_or_default(),
                                            );
                                        }
                                    },
                                );
                            }
                            "long_text" => {
                                ui.add(
                                    TextEdit::multiline(&mut value)
                                        .desired_rows(6)
                                        .desired_width(f32::INFINITY)
                                        .char_limit(4000),
                                );
                            }
                            _ => {
                                edit(ui, &mut value, "");
                                if s["kind"] == "number" {
                                    ui.small(format!("Range {} to {}", s["min"], s["max"]));
                                }
                            }
                        }
                        if value != old {
                            self.changes.insert(key.into(), value);
                        } else {
                            self.changes.remove(key);
                        }
                        if !txt(s, "help").is_empty() {
                            ui.small(txt(s, "help"));
                        }
                        ui.separator();
                    });
                }
            });
    }
}
#[test]
fn edits_are_partial_and_skip_secrets() {
    let b = json!({"settings":[{"key":"x","value":"off"},{"key":"token","kind":"secret"}]});
    let mut edits = BTreeMap::from([("x".into(), "on".into()), ("token".into(), "".into())]);
    let field = json!({"shown_when":{"key":"x","values":["on"]}});
    assert!(visible(&b, &field, &edits));
    assert_eq!(patch(&b, &edits), json!({"settings":{"x":"on"}}));
    edits.clear();
    assert!(!visible(&b, &field, &edits));
}

#[test]
fn inventory_filters_and_metadata() {
    let mut bots = Bots::default();
    bots.inventory(sample());
    bots.filter = 1;
    assert_eq!(bots.bots.iter().filter(|b| bots.matches(b)).count(), 1);
    bots.filter = 0;
    bots.search = "book".into();
    assert_eq!(bots.bots.iter().filter(|b| bots.matches(b)).count(), 1);
    if let Some(dir) = std::env::var_os("SHOJI_CONTRACT_DIR") {
        let path = std::path::PathBuf::from(dir).join("roster.json");
        bots.inventory(serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap());
        assert!(!bots.bots.is_empty());
        let ctx = Context::default();
        setup(&ctx);
        for bot in bots.bots.clone() {
            assert!(!txt(&bot, "id").is_empty());
            for field in items(&bot["settings"]) {
                assert!(matches!(
                    txt(field, "kind"),
                    "choice"
                        | "long_text"
                        | "number"
                        | "secret"
                        | "text"
                        | "time"
                        | "times"
                        | "toggle"
                        | "zone"
                ));
            }
            let _ = ctx.run(Default::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    bots.settings(ui, &bot);
                });
            });
            assert!(!bots.dirty());
        }
    }
}
