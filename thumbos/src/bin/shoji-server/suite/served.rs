//! The board chooses views and actions. Only this fixed vocabulary is interpreted.
use super::*;
use reqwest::Method;
use serde::Deserialize;
use time::{Date, OffsetDateTime, UtcOffset};

const CATALOG: &str = "/.well-known/miniframework";
fn path(s: &str) -> bool {
    s.starts_with('/')
        && s.len() <= 512
        && !s.contains("//")
        && !s.split('/').any(|p| matches!(p, "." | ".."))
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/.-_~".contains(&b))
}
fn query(s: &str) -> bool {
    s.starts_with('?')
        && s.len() <= 512
        && s[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"=&.-_~".contains(&b))
}
pub(crate) fn endpoint<'a>(v: &'a Value, rel: &str) -> Option<&'a str> {
    items(&v["links"])
        .iter()
        .find(|l| l["rel"] == rel)?
        .get("href")?
        .as_str()
        .filter(|s| path(s))
}
pub(super) fn discover(a: &mut Api) -> Result<Value> {
    let doc = a.get(CATALOG)?;
    if doc["schema"] != "miniframework.about/1" || endpoint(&doc, "shoji").is_none() {
        return Err("This server does not advertise a Shoji UI.".into());
    }
    Ok(doc)
}
fn local(t: OffsetDateTime) -> OffsetDateTime {
    t.to_offset(UtcOffset::local_offset_at(t).unwrap_or(UtcOffset::UTC))
}
fn date(sec: u64) -> String {
    if sec == 0 {
        return String::new();
    }
    let Ok(t) = OffsetDateTime::from_unix_timestamp(sec as i64) else {
        return String::new();
    };
    let t = local(t);
    format!("{} {:02}:{:02}", t.date(), t.hour(), t.minute())
}
fn timestamp(s: &str) -> Result<u64> {
    let s = s.trim();
    let (ymd, hm) = s
        .split_once(' ')
        .ok_or("Enter a date and time as YYYY-MM-DD HH:MM.")?;
    let mut parts = ymd.split('-');
    let (h, m) = hm.split_once(':').ok_or("Enter hours and minutes.")?;
    let day = Date::from_calendar_date(
        parts.next().unwrap_or("").parse()?,
        parts.next().unwrap_or("").parse::<u8>()?.try_into()?,
        parts.next().unwrap_or("").parse()?,
    )?;
    let wall = day.with_hms(h.parse()?, m.parse()?, 0)?;
    let offset = local(wall.assume_utc()).offset();
    let t = wall.assume_offset(local(wall.assume_offset(offset)).offset());
    let seconds = t.unix_timestamp().try_into()?;
    if date(seconds) != s {
        return Err("Check the local date and time (YYYY-MM-DD HH:MM).".into());
    }
    Ok(seconds)
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Control {
    kind: String,
    label: String,
    name: String,
    value: String,
    options: Vec<String>,
    target: String,
    method: String,
    next: String,
    time: u64,
    #[serde(skip)]
    checked: bool,
}
#[derive(Deserialize, Default)]
struct Screen {
    schema: String,
    heading: String,
    account: String,
    navigation: Vec<Control>,
    controls: Vec<Control>,
}
impl Screen {
    fn parse(v: Value) -> Result<Self> {
        let mut s: Self = serde_json::from_value(v)?;
        if s.schema != "shoji.ui/1"
            || s.navigation.len() > 24
            || s.controls.len() > 1024
            || s.navigation.iter().any(|c| c.kind != "link")
        {
            return Err("Unsupported Shoji screen.".into());
        }
        for c in s.navigation.iter_mut().chain(&mut s.controls) {
            let ok = match c.kind.as_str() {
                "row" | "link" => c.method == "GET" && query(&c.target),
                "submit" => {
                    matches!(c.method.as_str(), "POST" | "PUT")
                        && path(&c.target)
                        && c.target.starts_with("/api/v1/")
                        && query(&c.next)
                }
                "text" | "date" => true,
                "password" => {
                    c.value.clear();
                    !c.name.is_empty()
                }
                "check_id" => {
                    c.checked = c.options.iter().any(|v| v == "on");
                    !c.name.is_empty()
                }
                "choice" => {
                    c.options.contains(&c.value) && c.options.len() <= 64 && !c.name.is_empty()
                }
                "constant" | "integer" | "number" | "text_input" | "multiline" | "datetime" => {
                    !c.name.is_empty()
                }
                _ => false,
            };
            if !ok {
                return Err("Unsupported control or unsafe destination.".into());
            }
        }
        Ok(s)
    }
    fn body(&self) -> Result<Value> {
        let mut map = serde_json::Map::new();
        for c in &self.controls {
            let val = match c.kind.as_str() {
                "number" | "integer" => json!(
                    c.value
                        .trim()
                        .parse::<u64>()
                        .map_err(|_| format!("Check the number for {}.", c.label))?
                ),
                "datetime" => json!(timestamp(&c.value)?),
                "text_input" | "password" | "constant" | "multiline" | "choice" => json!(c.value),
                "check_id" => {
                    let ids = map
                        .entry(&c.name)
                        .or_insert(json!([]))
                        .as_array_mut()
                        .ok_or("Invalid selection")?;
                    if c.checked {
                        ids.push(json!(c.value.parse::<u64>()?));
                    }
                    continue;
                }
                _ => continue,
            };
            if map.insert(c.name.clone(), val).is_some() {
                return Err("Duplicate form field.".into());
            }
        }
        Ok(Value::Object(map))
    }
    fn draw(&mut self, ui: &mut Ui, dirty: &mut bool, filter: &mut String) -> Option<Action> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            for c in &self.navigation {
                if click(ui, &c.label) {
                    action = Some(Action::Go(c.target.clone()));
                }
            }
        });
        section(ui, &self.heading);
        let rows = self.controls.iter().filter(|c| c.kind == "row").count();
        if rows > 1 {
            ui.horizontal(|ui| {
                ui.label(format!("{rows} items"));
                edit(ui, filter, "Filter this page…");
            });
        }
        let needle = filter.trim().to_lowercase();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, c) in self.controls.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        let label = &c.label;
                        let stamp = date(c.time);
                        match c.kind.as_str() {
                            "row" => {
                                let detail = if stamp.is_empty() {
                                    c.value.clone()
                                } else {
                                    format!("{stamp}   ·   {}", c.value)
                                };
                                if !needle.is_empty()
                                    && !format!("{label} {detail}").to_lowercase().contains(&needle)
                                {
                                    return;
                                }
                                if row(
                                    ui,
                                    label,
                                    &detail,
                                    false,
                                    NAVY,
                                    if stamp.is_empty() {
                                        Some("folder")
                                    } else {
                                        Some("calendar")
                                    },
                                )
                                .clicked()
                                {
                                    action = Some(Action::Go(c.target.clone()));
                                }
                            }
                            "text" => {
                                if label.is_empty() {
                                    ui.label(&c.value);
                                } else {
                                    field(ui, label, &c.value);
                                }
                            }
                            "date" => field(ui, label, stamp),
                            "link" => {
                                if click(ui, label) {
                                    action = Some(Action::Go(c.target.clone()));
                                }
                            }
                            "submit" => {
                                ui.add_space(5.);
                                if click(ui, label) {
                                    action = Some(Action::Send(i));
                                }
                            }
                            "choice" => {
                                ui.horizontal_wrapped(|ui| {
                                    ui.strong(label);
                                    for option in &c.options {
                                        *dirty |= ui
                                            .radio_value(&mut c.value, option.clone(), option)
                                            .changed();
                                    }
                                });
                            }
                            "check_id" => {
                                *dirty |= ui
                                    .checkbox(&mut c.checked, format!("{label}  {stamp}"))
                                    .changed()
                            }
                            "text_input" | "password" | "datetime" | "number" | "multiline" => {
                                ui.strong(label);
                                let input = if c.kind == "multiline" {
                                    TextEdit::multiline(&mut c.value).desired_rows(3)
                                } else {
                                    TextEdit::singleline(&mut c.value)
                                        .password(c.kind == "password")
                                };
                                let hint = if c.kind == "datetime" {
                                    "YYYY-MM-DD HH:MM   (local time)"
                                } else {
                                    ""
                                };
                                *dirty |= ui
                                    .add(input.hint_text(hint).desired_width(f32::INFINITY))
                                    .changed();
                            }
                            _ => {}
                        }
                    });
                }
            });
        action
    }
}
enum Action {
    Go(String),
    Back,
    Refresh,
    Close,
    Send(usize),
}
struct Viewer {
    link: Link,
    page: BoardPage,
}
#[derive(Default)]
pub(super) struct BoardPage {
    doc: Value,
    screen: Screen,
    filter: String,
    current: String,
    requested: String,
    history: Vec<String>,
    pub(super) dirty: bool,
    confirm: Option<Action>,
    closing: bool,
    endpoints: bool,
}
pub(super) fn create(link: Link) -> Box<dyn eframe::App> {
    let mut app = Viewer {
        link,
        page: BoardPage::default(),
    };
    if app.link.preview {
        app.page.screen = Screen::parse(
            serde_json::from_str(include_str!("../../../../tests/party-sample.json")).unwrap(),
        )
        .unwrap();
        app.link.status = "OFFLINE SAMPLE    •    Shoji UI 1    •    No requests sent".into();
    } else {
        app.link.run("Discover", discover);
    }
    Box::new(app)
}
impl BoardPage {
    fn load(&mut self, link: &mut Link, query: String) {
        let Some(root) = endpoint(&self.doc, "shoji") else {
            link.run("Discover", discover);
            return;
        };
        let url = format!("{root}{query}");
        self.requested = query;
        link.run("Load", move |a| a.get(&url));
    }
    fn apply(&mut self, link: &mut Link, ctx: &Context, action: Action) -> Result<()> {
        match action {
            Action::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Action::Go(q) => self.load(link, q),
            Action::Refresh => self.load(link, self.current.clone()),
            Action::Back => {
                if let Some(q) = self.history.last() {
                    self.load(link, q.clone())
                }
            }
            Action::Send(i) => {
                let body = self.screen.body()?;
                let c = &self.screen.controls[i];
                let method = Method::from_bytes(c.method.as_bytes())?;
                let path = c.target.clone();
                self.requested = c.next.clone();
                for c in &mut self.screen.controls {
                    if c.kind == "password" {
                        c.value.clear();
                    }
                }
                link.run("Submit", move |a| {
                    a.send(method, &path, body).map(|_| Value::Null)
                });
            }
        }
        Ok(())
    }
    pub(super) fn receive(&mut self, link: &mut Link, tag: &str, v: Value) -> Result<()> {
        match tag {
            "Discover" => {
                self.doc = v;
                self.load(link, String::new());
            }
            "Health" => {
                link.status = format!(
                    "Health    •    {}",
                    v.get("status")
                        .or(v.get("ok"))
                        .unwrap_or(&Value::String("Responding".into()))
                );
            }
            "Submit" => {
                self.screen = Screen::default();
                self.history.clear();
                self.dirty = false;
                self.current = self.requested.clone();
                self.load(link, self.current.clone());
                link.status = "Accepted by the board. Loading updated screen…".into();
            }
            _ => {
                let screen = Screen::parse(v)?;
                if self.history.last() == Some(&self.requested) {
                    self.history.pop();
                } else if self.requested != self.current {
                    if self.history.len() >= 32 {
                        self.history.remove(0);
                    }
                    self.history.push(self.current.clone());
                }
                self.current = self.requested.clone();
                self.screen = screen;
                self.dirty = false;
                self.filter.clear();
                link.status = format!(
                    "{}    •    Shoji UI 1    •    {}",
                    txt(&self.doc, "title"),
                    endpoint(&self.doc, "shoji").unwrap_or_default()
                );
            }
        }
        Ok(())
    }
    pub(super) fn ui(&mut self, link: &mut Link, ctx: &Context, ui: &mut Ui) {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.monospace(&link.base);
            ui.strong(if self.screen.account.is_empty() {
                "Guest"
            } else {
                &self.screen.account
            });
            if self.dirty {
                ui.label("• Unsaved");
            }
            if link.preview {
                ui.strong("OFFLINE SAMPLE");
            }
        });
        if self.endpoints && self.confirm.is_none() {
            section(
                ui,
                format!(
                    "{}   /   {}",
                    txt(&self.doc, "title"),
                    txt(&self.doc, "version")
                ),
            );
            if click(ui, "Return to screen") {
                self.endpoints = false;
            }
            ScrollArea::vertical().id_salt("endpoints").show(ui, |ui| {
                field(ui, "Catalogue", CATALOG);
                for item in items(&self.doc["links"]).iter().take(64) {
                    let href = txt(item, "href");
                    if path(href) {
                        field(ui, txt(item, "rel"), href);
                    }
                }
            });
            return;
        }
        if let Some(pending) = &self.confirm {
            let submit = if let Action::Send(i) = pending {
                let c = &self.screen.controls[*i];
                section(ui, format!("{}?", c.label));
                ui.monospace(format!("{} {}{}", c.method, link.base, c.target));
                true
            } else {
                section(ui, "Discard unsaved edits?");
                false
            };
            if click(ui, if submit { "Confirm" } else { "Discard" }) {
                action = self.confirm.take();
            }
            if click(ui, "Cancel") {
                self.confirm = None;
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                if button(ui, "Back", !self.history.is_empty()).clicked() {
                    action = Some(Action::Back);
                }
                if click(ui, "Home") {
                    action = Some(Action::Go(String::new()));
                }
                if click(ui, "Refresh") {
                    action = Some(Action::Refresh);
                }
                if !self.doc.is_null() && click(ui, "Endpoints") {
                    self.endpoints = true;
                }
                if let Some(h) = endpoint(&self.doc, "health")
                    && click(ui, "Health")
                {
                    let path = h.to_owned();
                    link.run("Health", move |a| a.get(&path));
                }
            });
            ui.separator();
            action = action.or_else(|| self.screen.draw(ui, &mut self.dirty, &mut self.filter));
            if self.dirty || matches!(action, Some(Action::Send(_))) {
                self.confirm = action.take();
            }
        }
        if !link.preview
            && let Some(action) = action
            && let Err(e) = self.apply(link, ctx, action)
        {
            link.status = e.to_string();
        }
    }
}
impl Viewer {
    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.link.pending else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(65));
        let Ok((tag, api, result)) = rx.try_recv() else {
            return;
        };
        self.link.pending = None;
        let unauthorized = api.unauthorized;
        self.link.api = Some(api);
        if let Err(e) = result.and_then(|v| self.page.receive(&mut self.link, tag, v)) {
            if unauthorized && !self.page.screen.account.is_empty() {
                self.page.screen = Screen::default();
                self.page.current.clear();
                self.page.history.clear();
                self.page.dirty = false;
            }
            self.link.status = if unauthorized {
                e.to_string()
            } else if tag == "Submit" {
                format!("{e}   •   Check before resubmitting.")
            } else {
                format!("{e}   •   Try Refresh.")
            };
        }
    }
}
impl eframe::App for Viewer {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let busy = self.link.pending.is_some();
        if !self.page.closing
            && ctx.input(|i| i.viewport().close_requested())
            && (busy || self.page.dirty)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !busy {
                self.page.confirm = Some(Action::Close);
            }
        }
        let status = self.link.status.clone();
        console(ctx, "Shoji UI", &status, |ui| {
            ui.add_enabled_ui(!busy, |ui| self.page.ui(&mut self.link, ctx, ui));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_and_actions_stay_on_the_board() {
        let doc = json!({"links":[{"rel":"shoji","href":"/ui/screens"},{"rel":"health","href":"//other/health"}]});
        assert_eq!(endpoint(&doc, "shoji"), Some("/ui/screens"));
        assert_eq!(endpoint(&doc, "health"), None);
        for bad in [
            "/../admin",
            "//evil",
            "https://other/x",
            "/a\\b",
            "/a#b",
            "/%2e%2e",
        ] {
            assert!(!path(bad));
            assert!(!query(bad));
        }
        for c in [
            json!({"kind":"script"}),
            json!({"kind":"link","method":"GET","target":"/admin"}),
            json!({"kind":"submit","method":"POST","target":"/api/v1/../admin","next":"?home"}),
            json!({"kind":"submit","method":"DELETE","target":"/api/v1/users","next":"?home"}),
        ] {
            assert!(Screen::parse(json!({"schema":"shoji.ui/1","heading":"Test","account":"","navigation":[],"controls":[c]})).is_err());
        }
    }
    #[test]
    fn forms_keep_types_and_clear_selections() {
        let mut screen = Screen::parse(
            json!({"schema":"shoji.ui/1","heading":"Form","account":"","navigation":[],"controls":[
                {"kind":"check_id","name":"items","value":"4","options":["on"]},
                {"kind":"check_id","name":"items","value":"5"},
                {"kind":"integer","name":"revision","value":"3"},
                {"kind":"password","name":"secret","value":"example"},
                {"kind":"datetime","name":"when","value":"2027-07-05 12:45"}
            ]}),
        )
        .unwrap();
        let v = screen.body().unwrap();
        assert_eq!(v["items"], json!([4]));
        assert_eq!(v["revision"], 3);
        assert_eq!(v["secret"], "");
        assert_eq!(date(v["when"].as_u64().unwrap()), "2027-07-05 12:45");
        screen.controls[0].checked = false;
        assert_eq!(screen.body().unwrap()["items"], json!([]));
        assert!(timestamp("2027-02-31 10:01").is_err());
    }
    #[test]
    fn render_town_screens() {
        let Some(dir) = std::env::var_os("SHOJI_CONTRACT_DIR") else {
            return;
        };
        let screens: Vec<Value> = serde_json::from_slice(
            &std::fs::read(std::path::PathBuf::from(dir).join("town-screens.json")).unwrap(),
        )
        .unwrap();
        let ctx = Context::default();
        assert_eq!(screens.len(), 6);
        for page in screens {
            let mut screen = Screen::parse(page).unwrap();
            let _ = screen.body().unwrap();
            let output = ctx.run(Default::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let mut dirty = false;
                    assert!(screen.draw(ui, &mut dirty, &mut String::new()).is_none());
                    assert!(!dirty);
                });
            });
            assert!(!output.shapes.is_empty());
        }
    }
    #[test]
    fn render_contract_screens() {
        let Some(dir) = std::env::var_os("SHOJI_CONTRACT_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let bytes = std::fs::read(dir.join("screens.json")).unwrap();
        let pages: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
        assert!(pages.len() >= 16);
        let ctx = Context::default();
        let mut actions = vec![];
        for page in pages {
            let mut screen = Screen::parse(page).unwrap();
            for c in &mut screen.controls {
                if c.kind == "datetime" {
                    c.value = "2027-03-04 10:00".into();
                }
            }
            for c in &mut screen.controls {
                match c.name.as_str() {
                    "login" => c.value = "Local Test".into(),
                    "pin" => c.value = "1384".into(),
                    "name" => c.value = "Astronomy Club".into(),
                    "title" => c.value = "Viewing night".into(),
                    "place" => c.value = "Park".into(),
                    "start" => {
                        c.value = date((OffsetDateTime::now_utc().unix_timestamp() + 604800) as u64)
                    }
                    "status" if c.kind == "choice" => c.value = "going".into(),
                    _ => {}
                }
            }
            let body = screen.body().unwrap();
            for c in &screen.controls {
                if c.kind == "submit"
                    && matches!(
                        c.label.as_str(),
                        "Sign in" | "Create club" | "Schedule event" | "Create event" | "Save RSVP"
                    )
                {
                    actions.push(json!({"target":c.target,"method":c.method,"body":body}));
                }
            }
            let output = ctx.run(Default::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let mut dirty = false;
                    assert!(screen.draw(ui, &mut dirty, &mut String::new()).is_none());
                    assert!(!dirty);
                });
            });
            assert!(!output.shapes.is_empty());
        }
        assert_eq!(actions.len(), 4);
        std::fs::write(
            dir.join("actions.json"),
            serde_json::to_vec(&actions).unwrap(),
        )
        .unwrap();
    }
    #[test]
    #[ignore = "Read-only live check against the selected household board"]
    fn live_public_screen() {
        let mut a = Api::new(
            std::env::var("SHOJI_SERVICE").unwrap(),
            "--served".into(),
            std::env::var("SHOJI_SERVICE_IP").ok(),
            false,
        );
        let doc = discover(&mut a).unwrap();
        let root = endpoint(&doc, "shoji").unwrap();
        let view = Screen::parse(a.get(root).unwrap()).unwrap();
        assert!(view.account.is_empty());
        assert!(!view.navigation.is_empty());
        for c in &view.navigation {
            Screen::parse(a.get(&format!("{root}{}", c.target)).unwrap()).unwrap();
        }
        a.get(endpoint(&doc, "health").unwrap()).unwrap();
    }
}
