pub mod direct;
#[cfg(test)]
mod honya_tests;
mod interaction;
mod library;
mod style;
mod tide;
use library::{Chapters, Days, Meta, Stats};
use style::Style;
mod trust;
use trust::Trust;
mod draw;
mod r#type;
pub mod web;
use r#type::{lines, paginate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, String>;
fn disk(_: std::io::Error) -> String {
    "Storage unavailable. Check free space.".into()
}
const LIMIT: usize = 1_500_000;
const TOTAL: usize = 7_000_000;
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Book {
    meta: Meta,
    stats: Stats,
    cover: bool,
    digest: String,
    sd: bool,
    id: u32,
    title: String,
    bytes: usize,
    pos: u32,
}
#[derive(Clone, Serialize, Deserialize)]
struct Shelf {
    #[serde(default)]
    large_buttons: bool,
    #[serde(default)]
    style: Style,
    #[serde(default)]
    days: Days,
    #[serde(default)]
    minutes: u16,
    #[serde(default)]
    books_goal: u16,
    seq: u64,
    books: Vec<Book>,
    active: Option<u32>,
    size: usize,
    dark: bool,
    next: u32,
}
impl Shelf {
    fn save(&mut self, dir: &std::path::Path) -> Result<()> {
        self.seq += 1;
        let data = serde_json::to_vec(self).map_err(|_| "Invalid shelf")?;
        let mut f =
            fs::File::create(dir.join(format!("leaf{}.idx", self.seq % 2))).map_err(disk)?;
        f.write_all(&Sha256::digest(&data))
            .and_then(|_| f.write_all(&data))
            .and_then(|_| f.sync_all())
            .map_err(disk)
    }
    fn load(dir: &std::path::Path) -> Result<Self> {
        let mut exists = false;
        let best = (0..2)
            .filter_map(|i| {
                let path = dir.join(format!("leaf{i}.idx"));
                exists |= path.exists();
                let b = fs::read(path).ok()?;
                if b.get(..32)? != &Sha256::digest(&b[32..])[..] {
                    return None;
                }
                serde_json::from_slice::<Self>(&b[32..]).ok()
            })
            .max_by_key(|s| s.seq);
        if let Some(mut s) = best {
            if !s.style.valid() {
                return Err("Invalid settings".into());
            }
            s.style.0[0] = s.size.clamp(1, 4) - 1;
            if !s.dark && s.style.0[1] == 0 {
                s.style.0[1] = 1
            }
            for b in &s.books {
                b.meta.validate()?
            }
            return Ok(s);
        }
        if exists {
            return Err("Shelf unreadable. Files preserved.".into());
        }
        Ok(Self {
            seq: 0,
            large_buttons: false,
            style: Style::default(),
            days: Days::new(),
            minutes: 0,
            books_goal: 0,
            size: 2,
            dark: true,
            next: 3,
            active: None,
            books: vec![
                Book {
                    id: 1,
                    title: "Platform Twelve".into(),
                    bytes: 0,
                    pos: 0,
                    ..Default::default()
                },
                Book {
                    id: 2,
                    title: "A reader’s guide".into(),
                    bytes: 0,
                    pos: 0,
                    ..Default::default()
                },
            ],
        })
    }
}
#[derive(Clone, Copy)]
enum Devices {
    List,
    Confirm(Option<u32>),
}
pub struct Reader {
    hotspot: direct::Hotspot,
    radio_ready: bool,
    settings: Option<usize>,
    auto_rot: usize,
    chrome: bool,
    home_hint: Option<Instant>,
    toc_page: Option<usize>,
    chapters: Chapters,
    since: Instant,
    session: u64,
    sd: Option<PathBuf>,
    resume_sd: Option<u32>,
    sd_bytes: u64,
    pending: Option<(Instant, usize, usize)>,
    usb_in: String,
    usb_out: String,
    usb_ticket: String,
    cover_slot: Option<u64>,
    cover_image: Vec<u8>,
    force_clock: bool,
    forced_day: u64,
    tide: tide::Tide,
    notice: Option<(&'static str, Instant)>,
    trust: Trust,
    devices: Option<Devices>,
    dir: PathBuf,
    shelf: Shelf,
    text: String,
    pages: Vec<u32>,
    page: usize,
    first: usize,
    jump: bool,
    pairing: Option<(String, Instant, u8)>,
    sessions: Vec<(String, Instant)>,
    revision: u64,
    touches: u32,
    chip: Option<u8>,
    error: Option<String>,
    frames: u32,
    address: Option<String>,
    upload: Option<(String, String, usize)>,
}
fn random() -> String {
    let mut b = [0; 16];
    getrandom::getrandom(&mut b).expect("hardware RNG");
    format!("{:032x}", u128::from_le_bytes(b))
}
impl Reader {
    pub fn open(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&dir).map_err(disk)?;
        let shelf = Shelf::load(&dir)?;
        for i in 0..2 {
            let f = dir.join(format!("font{i}.bin"));
            if fs::metadata(&f).is_ok_and(|m| m.len() < 100_000) {
                if let Ok(data) = fs::read(f) {
                    r#type::install(i, data);
                }
            }
        }
        #[cfg(not(target_os = "espidf"))]
        let storage = Box::new(miniframework::kv::FileKv::open(dir.join("access")).map_err(disk)?);
        #[cfg(target_os = "espidf")]
        let storage = Box::new(miniframework::kv::MemKv::default());
        let mut me = Self {
            hotspot: direct::Hotspot::default(),
            radio_ready: false,
            tide: tide::Tide::default(),
            settings: None,
            auto_rot: 0,
            chrome: false,
            home_hint: None,
            toc_page: None,
            chapters: vec![],
            since: Instant::now(),
            session: 0,
            sd: None,
            resume_sd: None,
            sd_bytes: 0,
            pending: None,
            usb_in: String::new(),
            usb_out: String::new(),
            usb_ticket: String::new(),
            cover_slot: None,
            cover_image: vec![],
            force_clock: false,
            forced_day: 0,
            notice: None,
            trust: Trust::open(storage),
            devices: None,
            dir,
            shelf,
            text: String::new(),
            pages: vec![],
            page: 0,
            first: 0,
            jump: false,
            pairing: None,
            sessions: vec![],
            revision: 1,
            touches: 0,
            chip: None,
            error: None,
            frames: 0,
            address: None,
            upload: None,
        };
        if let Some(id) = me.shelf.active {
            if me.select(id).is_err() {
                if me.book().is_some_and(|b| b.sd) {
                    me.resume_sd = Some(id)
                }
                me.shelf.active = None;
            }
        }
        Ok(me)
    }
    fn book(&self) -> Option<&Book> {
        self.shelf
            .books
            .iter()
            .find(|b| Some(b.id) == self.shelf.active)
    }
    fn used(&self) -> usize {
        self.shelf.books.iter().map(|b| b.bytes).sum()
    }
    fn file(&self, id: u32) -> PathBuf {
        self.asset(id, "txt")
    }
    pub fn storage(&mut self, dir: PathBuf, bytes: u64) {
        self.sd = Some(dir);
        self.sd_bytes = bytes;
        if let Some(id) = self.resume_sd.take() {
            let _ = self.select(id);
        }
    }
    fn book_dir(&self, id: u32) -> &std::path::Path {
        if self
            .shelf
            .books
            .iter()
            .find(|b| b.id == id)
            .map_or(self.sd.is_some(), |b| b.sd)
        {
            self.sd
                .as_deref()
                .unwrap_or(std::path::Path::new("/missing"))
        } else {
            &self.dir
        }
    }
    fn read_book(&self, id: u32) -> Result<String> {
        if id > 2 && fs::metadata(self.file(id)).map_err(disk)?.len() > LIMIT as u64 {
            return Err("Book too large".into());
        }
        Ok(match id {
            1 => include_str!("../story.txt").into(),
            2 => include_str!("../guide.txt").into(),
            _ => fs::read_to_string(self.file(id)).map_err(disk)?,
        })
    }
    fn select(&mut self, id: u32) -> Result<()> {
        self.shelf
            .books
            .iter()
            .find(|b| b.id == id)
            .ok_or("Unknown book")?;
        let text = self.read_book(id)?;
        self.chapters = self.toc(id);
        self.chrome = false;
        self.since = Instant::now();
        self.session = 0;
        if text.is_empty() || text.len() > LIMIT {
            return Err("Invalid book".into());
        }
        self.text = text;
        self.shelf.active = Some(id);
        self.home_hint = self.layout().full.then(Instant::now);
        self.reflow();
        Ok(())
    }
    fn reflow(&mut self) {
        if let Some(book) = self.book() {
            let pos = book.pos;
            let layout = self.layout();
            self.pages.clear();
            let mut start = 0;
            for end in self
                .chapters
                .iter()
                .map(|c| c.0)
                .chain(std::iter::once(self.text.len()))
            {
                if end > start && end <= self.text.len() && self.text.is_char_boundary(end) {
                    self.pages.extend(
                        paginate(&self.text[start..end], layout)
                            .into_iter()
                            .map(|n| n + start as u32),
                    );
                    start = end
                }
            }
            self.page = self.pages.partition_point(|p| *p <= pos).saturating_sub(1);
        }
    }
    fn current(&self) -> Vec<String> {
        self.pages.get(self.page).map_or_else(Vec::new, |p| {
            lines(self.page_text(*p as usize), self.layout())
        })
    }
    fn page_text(&self, at: usize) -> &str {
        let end = self
            .pages
            .get(self.page + 1)
            .map_or(self.text.len(), |n| *n as usize);
        &self.text[at..end]
    }
    fn state(&self) -> Value {
        json!({
            "books": self.shelf.books, "active": self.shelf.active,
            "size": self.shelf.size, "dark": self.shelf.dark,
            "page": self.pages.get(self.page).map(|_|self.page+1),
            "pages": self.pages.len(), "lines": self.current(), "clock": self.tide.active,
            "large_buttons": self.shelf.large_buttons,
            "style": self.shelf.style, "fonts": r#type::installed(), "options": style::FIELDS,
            "personas":style::PERSONAS,"effective": self.style(), "section": self.section(),
            "date": self.day(), "minutes": self.shelf.minutes, "goal": self.shelf.books_goal,
            "sd": self.sd_bytes, "capacity": if self.sd.is_some(){self.sd_bytes}else{TOTAL as u64},
            "used": self.used(), "limit": LIMIT, "version": self.shelf.seq,
            "touches": self.touches, "touch_chip": self.chip, "frames": self.frames
        })
    }
    fn control(&mut self, action: &str, n: usize) -> Result<()> {
        if self.tide.wake() {
            self.since = Instant::now();
            self.session = 0;
            self.revision += 1;
        }
        if action == "clock" {
            self.start_clock();
            return Ok(());
        }
        self.jump = false;
        self.toc_page = None;
        self.settings = None;
        self.pending = None;
        self.pairing = None;
        let old = self.shelf.clone();
        match action {
            "chapter" => return self.jump_chapter(n),
            "shelf" => {
                self.chapters.clear();
                self.chrome = false;
                self.session = 0;
                self.shelf.active = None;
                self.text = String::new();
                self.pages.clear();
                self.page = 0;
            }
            "open" => {
                let id = n.try_into().map_err(|_| "Bad ID")?;
                self.select(id)?;
                let b = self.shelf.books.iter_mut().find(|b| b.id == id).unwrap();
                if b.meta.status == 0 {
                    b.meta.status = 1
                }
                if b.stats.total == 0 {
                    b.stats.total = self.text.split_whitespace().count() as u32
                }
            }
            "buttons" if n <= 1 => return self.save_preferences(self.shelf.style, false, n == 1),
            "persona" => {
                let p = style::PERSONAS.get(n).ok_or("Unknown preset")?;
                return self.save_style(p.style, false);
            }
            "size" => {
                let mut s = self.style();
                s.0[0] = (s.0[0] + 1) % 4;
                return self.save_style(s, self.book().is_some_and(|b| b.meta.profile.is_some()));
            }
            "theme" => {
                let mut s = self.style();
                s.0[1] = usize::from(s.0[1] == 0);
                return self.save_style(s, self.book().is_some_and(|b| b.meta.profile.is_some()));
            }
            "next" | "back" | "goto" if self.book().is_some() => {
                if action == "next" && self.page + 1 == self.pages.len() {
                    return Ok(());
                }
                self.record(action == "next");
                self.page = match action {
                    "next" => (self.page + 1).min(self.pages.len() - 1),
                    "back" => self.page.saturating_sub(1),
                    _ if n > 0 && n <= self.pages.len() => n - 1,
                    _ => return Err("Page out of range".into()),
                };
                let b = self
                    .shelf
                    .books
                    .iter_mut()
                    .find(|b| Some(b.id) == self.shelf.active)
                    .unwrap();
                if self.pages[self.page] == b.pos {
                    return Ok(());
                }
                b.pos = self.pages[self.page];
            }
            "delete" if n > 2 && n <= 999999 => {
                let index = self
                    .shelf
                    .books
                    .iter()
                    .position(|b| b.id == n as u32)
                    .ok_or("Unknown book")?;
                if Some(n as u32) == self.shelf.active {
                    return Err("Return to the shelf before removing this book".into());
                }
                if self.shelf.books[index].sd && self.sd.is_none() {
                    return Err("Insert card and reboot first".into());
                }
                self.shelf.books.remove(index);
                self.first = 0;
            }
            _ => return Err("Unavailable action".into()),
        }
        self.revision += 1;
        if let Err(e) = self.shelf.save(&self.dir) {
            self.shelf = old;
            if let Some(id) = self.shelf.active {
                self.select(id)?
            } else {
                self.pages.clear();
                self.text.clear()
            }
            return Err(e);
        }
        if action == "delete" {
            self.shelf.save(&self.dir)?;
            let dir = if old.books.iter().any(|b| b.id == n as u32 && b.sd) {
                self.sd.as_ref().ok_or("SD unavailable")?
            } else {
                &self.dir
            };
            for ext in ["txt", "toc", "rgb"] {
                let file = dir.join(format!("nl{n:06}.{ext}"));
                if file.exists() {
                    fs::remove_file(file).map_err(disk)?;
                }
            }
        }
        Ok(())
    }
    fn import(&mut self, v: &Value) -> Result<Value> {
        let temp = self.book_dir(self.shelf.next).join("nladd.tmp");
        let offset = v["offset"].as_u64().ok_or("Missing offset")?;
        if offset > LIMIT as u64 {
            return Err("Book is too large".into());
        }
        let chunk = v["text"].as_str().ok_or("Expected text")?;
        if chunk.is_empty() || chunk.contains('\0') {
            return Err("Empty or binary input".into());
        }
        if offset == 0 {
            let title = v["title"].as_str().unwrap_or_default().trim();
            if title.is_empty() || title.len() > 160 || title.chars().any(char::is_control) {
                return Err("Use a title of 1–160 bytes".into());
            }
            if self.shelf.next > 999999 {
                return Err("Shelf full".into());
            }
            fs::File::create(&temp).map_err(disk)?;
            self.upload = Some((random(), title.into(), 0));
        }
        let (id, title, at) = self.upload.clone().ok_or("Restart import")?;
        if offset != at as u64 || (at > 0 && v["upload"] != id) {
            return Err("Import offset changed. Restart import.".into());
        }
        let end = at + chunk.len();
        if end > LIMIT
            || (self.sd.is_none()
                && self
                    .shelf
                    .books
                    .iter()
                    .filter(|b| !b.sd)
                    .map(|b| b.bytes)
                    .sum::<usize>()
                    + end
                    > TOTAL)
        {
            return Err("Book or shelf limit exceeded".into());
        }
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(&temp)
            .map_err(disk)?;
        if f.metadata().map_err(disk)?.len() != offset {
            return Err("Restart import".into());
        }
        f.write_all(chunk.as_bytes()).map_err(disk)?;
        if v["finish"] != true {
            self.upload = Some((id.clone(), title, end));
            return Ok(json!({"upload":id,"offset":end}));
        }
        f.sync_all().map_err(disk)?;
        drop(f);
        let number = self.shelf.next;
        let text = fs::read_to_string(&temp).map_err(disk)?;
        let digest = library::digest(&text);
        if let Some(b) = self.shelf.books.iter().find(|b| {
            b.digest == digest
                || (b.digest.is_empty()
                    && self
                        .read_book(b.id)
                        .is_ok_and(|v| library::digest(&v) == digest))
        }) {
            self.upload = None;
            let _ = fs::remove_file(&temp);
            return Ok(json!({"duplicate":true,"id":b.id,"offset":end}));
        }
        if self.shelf.books.len() >= 50 {
            self.upload = None;
            let _ = fs::remove_file(&temp);
            return Err("All 50 slots are in use. Archive and remove a book first.".into());
        }
        let stats = Stats {
            total: text.split_whitespace().count() as u32,
            ..Default::default()
        };
        drop(text);
        let file = self.file(number);
        if file.exists() {
            return Err("File already exists on card. Original preserved.".into());
        }
        fs::rename(temp, &file).map_err(disk)?;
        self.upload = None;
        let mut next = self.shelf.clone();
        next.next += 1;
        next.books.insert(
            0,
            Book {
                id: number,
                title,
                bytes: end,
                pos: 0,
                digest,
                sd: self.sd.is_some(),
                stats,
                ..Default::default()
            },
        );
        if let Err(e) = next.save(&self.dir) {
            let _ = fs::remove_file(file);
            return Err(e);
        }
        self.tide.wake();
        self.shelf = next;
        self.first = 0;
        self.revision += 1;
        Ok(json!({"id":number,"offset":end}))
    }
    #[cfg(target_os = "espidf")]
    pub fn use_nvs(&mut self, store: impl miniframework::kv::Kv) {
        self.trust = Trust::open(Box::new(store));
        self.revision += 1;
    }
    fn start_clock(&mut self) {
        self.pairing = None;
        self.settings = None;
        self.toc_page = None;
        self.devices = None;
        self.jump = false;
        self.force_clock = true;
        self.forced_day = self.day();
        self.cover_image.clear();
        self.cover_slot = None;
        self.tide.active = true;
        self.revision += 1;
    }
    pub fn motion(&mut self, g: [i16; 3]) {
        self.orient(g);
        self.tide.accel = Some(g);
        self.tide.samples = self.tide.samples.wrapping_add(1)
    }
    pub fn clock_visible(&self) -> bool {
        self.tide.active
    }
    fn pair(&mut self) {
        self.tide.wake();
        self.settings = None;
        self.toc_page = None;
        self.devices = None;
        let n = u32::from_str_radix(&random()[..8], 16).unwrap() % 1_000_000;
        self.pairing = Some((format!("{n:06}"), Instant::now(), 5));
        self.revision += 1
    }
    pub fn tick(&mut self) {
        self.update_idle();
        if self
            .home_hint
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.home_hint = None;
            self.revision += 1;
        }
        if self
            .notice
            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_secs(30))
        {
            self.notice = None;
            self.revision += 1;
        }
        if self.pairing.is_none()
            && self.devices.is_none()
            && self.settings.is_none()
            && self.error.is_none()
            && self.cover_image.is_empty()
            && self.tide.due(self.shelf.active.is_some())
        {
            self.revision += 1;
        }
        if self
            .pairing
            .as_ref()
            .is_some_and(|(_, t, _)| t.elapsed() > Duration::from_secs(180))
        {
            self.pairing = None;
            self.revision += 1
        }
    }
    pub fn radio_ready(&mut self) {
        self.radio_ready = true;
    }
    pub fn network(&mut self, ip: Option<String>) {
        if self.address != ip {
            self.address = ip;
            self.revision += 1;
        }
    }
    // The original physical interface accepts text and probes. The authenticated
    // desk operation adds private library access without exporting credentials.
    pub fn usb(&mut self, line: &[u8]) -> Option<Value> {
        let body: Value = serde_json::from_slice(line.strip_prefix(b"NL1 ")?).ok()?;
        let seq = body["seq"].as_u64()?;
        let mut reply = match body["op"].as_str()? {
            "desk" => self.desk(&body).unwrap_or_else(|e| json!({"error":e})),
            "notice" => {
                // USB events select fixed local copy. Never render arbitrary serial text.
                let kind = match body["kind"].as_str()? {
                    "T3" => "T3",
                    "TEST" => "TEST",
                    "PING" => "PING",
                    "DONE" => "DONE",
                    _ => return None,
                };
                if !self.notice.is_some_and(|(k, _)| k == "T3" && kind != "T3") {
                    self.notice = Some((kind, Instant::now()));
                    self.revision += 1;
                }
                json!({"notice":self.notice.map(|(k,_)| k)})
            }
            "time" | "clock" => {
                self.tide.sync(body["utc"].as_u64()?);
                if body["op"] == "clock" {
                    self.start_clock()
                }
                json!({"utc":self.tide.now(),"clock":self.tide.active})
            }
            "probe" => {
                json!({"honya":1,"server":self.radio_ready,"hotspot":self.hotspot.online,"sd":self.sd_bytes,"books":self.shelf.books.len(),"used":self.used(),"clock":self.tide.active,"utc":self.tide.now(),"accel":self.tide.accel,"samples":self.tide.samples,"frames":self.frames,"touch_chip":self.chip,"taps":self.touches,"ip":self.address,"page":self.pages.get(self.page).map(|_|self.page+1)})
            }
            "import" => self
                .import(&body)
                .unwrap_or_else(|message| json!({"error":message})),
            _ => return None,
        };
        reply["seq"] = json!(seq);
        Some(reply)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn panel(&mut self, chip: Option<u8>) {
        self.chip = chip
    }
    pub fn painted(&mut self) {
        self.frames += 1
    }
    pub fn tap(&mut self, x: usize, y: usize) {
        self.touches += 1;
        self.home_hint = None;
        self.revision += 1;
        if self.notice.take().is_some() {
            return;
        }
        if self.tide.wake() {
            self.force_clock = false;
            self.session = 0;
            self.since = Instant::now();
            return;
        }
        if self.error.take().is_some() {
            return;
        }
        if self.handle_menu(x, y) {
            return;
        }
        let (x, y) = self.logical(x, y);
        if let Some(screen) = self.devices.take() {
            match screen {
                Devices::List => {
                    if (42..264).contains(&y) {
                        self.devices = self
                            .trust
                            .names()
                            .get((y - 42) / 37)
                            .map(|(id, _)| Devices::Confirm(Some(*id)))
                            .or(Some(Devices::List));
                    } else if y >= 272 && x >= 106 {
                        self.devices = Some(Devices::Confirm(None))
                    }
                }
                Devices::Confirm(slot) => {
                    self.devices = Some(Devices::List);
                    if y >= 246 && x >= 116 {
                        if let Err(e) = self.trust.forget(slot) {
                            self.error = Some(e)
                        } else if slot.is_none() {
                            self.sessions.clear();
                        }
                    }
                }
            }
            return;
        }
        if self.pairing.is_some() && (198..249).contains(&y) {
            self.request_direct(self.hotspot.key.is_none());
            return;
        }
        if self.pairing.take().is_some() {
            if y >= 254 && x >= 102 {
                self.devices = Some(Devices::List);
            }
            return;
        }
        let (op, n) = if self.shelf.active.is_none() {
            let grid = self.controls();
            if y < grid.top {
                if x < 165 {
                    self.settings = Some(0)
                } else {
                    self.start_clock();
                }
                return;
            }
            if let Some(row) = grid.row(y) {
                let Some(b) = self.shelf.books.get(self.first + row) else {
                    return;
                };
                ("open", b.id as usize)
            } else if x < 68 {
                self.first = self.first.saturating_sub(grid.rows);
                return;
            } else if x >= 172 {
                if self.first + grid.rows < self.shelf.books.len() {
                    self.first += grid.rows
                }
                return;
            } else {
                self.pair();
                return;
            }
        } else if self.jump {
            self.jump = false;
            if y < 42 && x >= 160 {
                self.home();
                return;
            }
            if !(42..282).contains(&y) {
                return;
            }
            let slot = (y - 42) / 48 * 2 + usize::from(x >= 120);
            ("goto", 1 + (self.pages.len() - 1) * slot / 9)
        } else if self.style().0[9] == 1
            && x.abs_diff(self.layout().width() as usize / 2) < 40
            && (self.layout().full
                || (self.layout().top() as usize..self.layout().bottom() as usize).contains(&y))
        {
            self.chrome = !self.chrome;
            self.reflow();
            return;
        } else if !self.layout().full && y < self.layout().top() as usize {
            let third = self.layout().width() as usize / 3;
            if x >= 2 * third {
                self.settings = Some(0);
                return;
            }
            if x >= third {
                self.contents_menu();
                return;
            }
            ("shelf", 0)
        } else if !self.layout().full && y >= self.layout().bottom() as usize {
            if x < 65 {
                ("size", 0)
            } else if x > self.layout().width() as usize - 65 {
                ("theme", 0)
            } else {
                self.jump = true;
                return;
            }
        } else if (x < self.layout().width() as usize * 7 / 16) != (self.style().0[10] == 1) {
            ("back", 0)
        } else {
            ("next", 0)
        };
        if let Err(e) = self.control(op, n) {
            self.error = Some(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reader() -> Reader {
        Reader::open(std::env::temp_dir().join(random())).unwrap()
    }
    #[test]
    fn read_change_size_reboot() {
        let mut r = reader();
        r.tap(95, 80);
        assert_eq!(r.shelf.active, Some(1));
        r.tap(180, 120);
        assert_eq!(r.page, 1);
        let pos = r.book().unwrap().pos;
        r.tap(25, 308);
        assert_eq!(r.shelf.size, 3);
        let mut new = Reader::open(r.dir.clone()).unwrap();
        assert_eq!(new.book().unwrap().pos, pos);
        assert_eq!(new.page, r.page);
        new.tap(117, 304);
        assert!(new.jump);
        new.tap(185, 249);
        assert_eq!(new.page, new.pages.len() - 1);
        new.tap(11, 16);
        assert_eq!(new.shelf.active, None);
        new.tap(120, 298);
        assert!(new.pairing.is_some());
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn import_offset_and_delete() {
        let mut r = reader();
        let first = r
            .import(&json!({"title":"Paths / ../","text":"café","offset":0}))
            .unwrap();
        assert_eq!(first["offset"], 5);
        assert!(r
            .import(&json!({"upload":"no","offset":5,"text":"more"}))
            .is_err());
        assert_eq!(r.shelf.books.len(), 2);
        r.import(&json!({"upload":first["upload"],"offset":5,"text":" tea","finish":true}))
            .unwrap();
        r.tap(40, 81);
        assert_eq!(r.text, "café tea");
        assert!(r.control("delete", 3).is_err());
        r.control("shelf", 0).unwrap();
        r.control("delete", 3).unwrap();
        assert!(!r.file(3).exists());
        assert!(r.control("delete", 2).is_err());
        assert_eq!(Reader::open(r.dir.clone()).unwrap().shelf.books.len(), 2);
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn glyphs_wrap_and_fit() {
        let text = "‘Neonleaf’ — Émile… café ".repeat(1000);
        for size in 1..=3 {
            let mut l = reader().layout();
            l.style.0[0] = size - 1;
            let pages = paginate(&text, l);
            assert!(pages.len() > 20);
            for p in pages {
                for line in lines(&text[p as usize..], l) {
                    assert!(r#type::width(&line, size) <= 216)
                }
            }
        }
    }
    #[test]
    fn recent_snapshot_corruption() {
        let mut r = reader();
        r.tap(90, 71);
        r.tap(176, 110);
        fs::write(r.dir.join("leaf0.idx"), [0, 1]).unwrap();
        let old = Reader::open(r.dir.clone()).unwrap();
        assert_eq!(old.shelf.active, Some(1));
        assert_eq!(old.page, 0);
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn usb_notices_are_transient() {
        let mut r = reader();
        r.start_clock();
        assert!(r
            .usb(br#"NL1 {"op":"notice","kind":"other","seq":1}"#)
            .is_none());
        let a = r
            .usb(br#"NL1 {"op":"notice","kind":"T3","seq":2}"#)
            .unwrap();
        assert_eq!(a["notice"], "T3");
        let b = r
            .usb(br#"NL1 {"op":"notice","kind":"TEST","seq":3}"#)
            .unwrap();
        assert_eq!(b["notice"], "T3");
        assert!(!r.frame().is_empty());
        r.tap(42, 42);
        assert!(r.notice.is_none() && r.tide.active);
        r.notice = Some(("PING", Instant::now() - Duration::from_secs(31)));
        r.tick();
        assert!(r.notice.is_none());
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn usb_protocol() {
        let mut r = reader();
        assert!(r.usb(br#"NL1 {"op":"read","seq":1}"#).is_none());
        let response=r.usb(br#"NL1 {"op":"import","offset":0,"title":"Reading","text":"Via USB","finish":true,"seq":2}"#).unwrap();
        assert_eq!(response["offset"], 7);
        let mut restored = Reader::open(r.dir.clone()).unwrap();
        restored.tap(100, 70);
        assert_eq!(restored.text, "Via USB");
        fs::remove_dir_all(r.dir).unwrap();
    }
    #[test]
    fn touchscreen_revocation() {
        let mut r = reader();
        r.trust.issue("Desktop", None).unwrap();
        r.trust.issue("Phone", None).unwrap();
        let mut r = Reader::open(r.dir.clone()).unwrap();
        assert_eq!(r.trust.names().len(), 2);
        r.tap(120, 295);
        r.tap(170, 286);
        assert!(r.pairing.is_none());
        assert!(matches!(r.devices, Some(Devices::List)));
        r.tap(70, 53);
        r.tap(34, 270); // cancel
        assert_eq!(r.trust.names().len(), 2);
        r.tap(80, 55);
        r.tap(190, 270);
        let mut r = Reader::open(r.dir.clone()).unwrap();
        assert_eq!(r.trust.names(), &[(2, "Phone".to_string())]);
        r.tap(120, 295);
        r.tap(170, 286);
        r.tap(190, 290);
        r.tap(190, 270);
        assert!(Reader::open(r.dir.clone())
            .unwrap()
            .trust
            .names()
            .is_empty());
        assert_eq!(r.shelf.books.len(), 2);
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn clock_wake_keeps_page() {
        let mut r = reader();
        r.tap(199, 16);
        assert!(r.clock_visible());
        r.tap(128, 80);
        assert!(!r.clock_visible() && r.shelf.active.is_none());
        r.tap(112, 80);
        r.tap(169, 210);
        let page = r.page;
        let seq = r.shelf.seq;
        r.start_clock();
        assert_eq!(r.frame().len(), 240 * 320 * 2);
        r.tap(200, 148);
        assert!(!r.clock_visible());
        assert_eq!(page, r.page);
        assert_eq!(seq, r.shelf.seq);
        fs::remove_dir_all(r.dir).unwrap()
    }
    #[test]
    fn panel_preview() {
        let mut r = reader();
        fs::create_dir_all(".local").unwrap();
        for (i, (x, y)) in [(28, 80), (201, 301), (30, 304), (0, 0)]
            .into_iter()
            .enumerate()
        {
            let frame = r.frame();
            assert_eq!(frame.len(), 153600);
            fs::write(format!(".local/preview{i}.rgb"), frame).unwrap();
            r.tap(x, y)
        }
        fs::remove_dir_all(r.dir).unwrap()
    }
}
