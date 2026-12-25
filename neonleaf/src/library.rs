use super::*;
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
};

pub type Chapters = Vec<(usize, String)>;
pub const COVER: usize = 80 * 112;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub author: String,
    pub tags: String,
    pub status: u8,
    pub profile: Option<Style>,
    pub source: String,
}
impl Meta {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.author.len() > 120
            || self.tags.len() > 120
            || self.source.len() > 80
            || self.status > 4
            || self.profile.is_some_and(|p| !p.valid())
            || [&self.author, &self.tags, &self.source]
                .iter()
                .any(|s| s.chars().any(char::is_control))
        {
            return Err("Check author, collections, source, status or profile".into());
        }
        Ok(())
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub seconds: u64,
    pub words: u64,
    pub turns: u64,
    pub longest: u64,
    pub finished: Option<u64>,
    pub total: u32,
}
pub type Days = BTreeMap<u64, u64>;
pub fn digest(s: &str) -> String {
    let mut hash = Sha256::new();
    // Ignore changes to case, spacing and punctuation in different editions.
    let mut buf = String::with_capacity(4096);
    for c in s
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
    {
        buf.push(c);
        if buf.len() >= 4092 {
            hash.update(buf.as_bytes());
            buf.clear()
        }
    }
    hash.update(buf.as_bytes());
    format!("{:x}", hash.finalize())
}
fn id(b: &Value) -> Result<u32> {
    b["id"]
        .as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or("Select a book".into())
}
fn offset(b: &Value) -> Result<usize> {
    b["offset"]
        .as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or("Missing offset".into())
}
fn hex(v: &str) -> Result<Vec<u8>> {
    if !v.is_ascii() || !v.len().is_multiple_of(2) {
        return Err("Invalid pixels".into());
    }
    (0..v.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&v[i..i + 2], 16).map_err(|_| "Invalid pixels".into()))
        .collect()
}
pub fn bytes_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}
impl Reader {
    pub(crate) fn commit(&mut self, mut next: Shelf) -> Result<()> {
        next.save(&self.dir)?;
        self.shelf = next;
        self.revision += 1;
        Ok(())
    }
    pub(crate) fn day(&self) -> u64 {
        self.tide.now().map(tide::day).unwrap_or(0)
    }
    pub(crate) fn record(&mut self, forward: bool) {
        let elapsed = self.since.elapsed().as_secs();
        self.since = Instant::now();
        if !forward || !(2..=240).contains(&elapsed) || self.tide.active {
            self.session = 0;
            return;
        }
        let day = self.day();
        let words = self
            .current()
            .iter()
            .map(|l| l.split_whitespace().count() as u64)
            .sum::<u64>();
        if let Some(book) = self
            .shelf
            .books
            .iter_mut()
            .find(|b| Some(b.id) == self.shelf.active)
        {
            self.session += elapsed;
            book.stats.seconds = book.stats.seconds.saturating_add(elapsed);
            book.stats.words = book.stats.words.saturating_add(words);
            book.stats.turns = book.stats.turns.saturating_add(1);
            book.stats.longest = book.stats.longest.max(self.session);
            let d = self.shelf.days.entry(day).or_default();
            *d = d.saturating_add(elapsed);
            if self.shelf.days.len() > 730 {
                self.shelf.days.pop_first();
            }
        }
    }
    pub(crate) fn asset(&self, id: u32, ext: &str) -> PathBuf {
        self.book_dir(id).join(format!("nl{id:06}.{ext}"))
    }
    pub(crate) fn toc(&self, id: u32) -> Chapters {
        if !fs::metadata(self.asset(id, "toc")).is_ok_and(|m| m.len() <= 20000) {
            return vec![];
        }
        fs::read(self.asset(id, "toc"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub(crate) fn section(&self) -> usize {
        self.chapters
            .partition_point(|(at, _)| {
                *at <= self.pages.get(self.page).copied().unwrap_or_default() as usize
            })
            .saturating_sub(1)
    }
    pub(crate) fn jump_chapter(&mut self, i: usize) -> Result<()> {
        let at = self.chapters.get(i).ok_or("No such chapter")?.0;
        let n = self.pages.partition_point(|p| *p as usize <= at).max(1);
        self.control("goto", n)
    }
    pub(crate) fn library(&mut self, path: &str, b: &Value) -> Result<Value> {
        if path == "font" {
            let i = b["pack"]
                .as_u64()
                .filter(|i| *i < 2)
                .ok_or("Unknown pack")? as usize;
            let data = hex(b["data"].as_str().ok_or("Missing font data")?)?;
            let tmp = self.dir.join("font.tmp");
            let at = offset(b)?;
            if at == 0 {
                fs::File::create(&tmp).map_err(disk)?;
            }
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(&tmp)
                .map_err(disk)?;
            if file.metadata().map_err(disk)?.len() != at as u64 || at + data.len() > 100_000 {
                return Err("Restart font transfer".into());
            }
            file.write_all(&data).map_err(disk)?;
            drop(file);
            if b["finish"] == true {
                let bytes = fs::read(&tmp).map_err(disk)?;
                if !r#type::install(i, bytes) {
                    return Err("Use a pack matching this firmware".into());
                }
                fs::rename(&tmp, self.dir.join(format!("font{i}.bin"))).map_err(disk)?;
                self.reflow();
                self.revision += 1;
            }
            return Ok(json!({"offset":at+data.len()}));
        }
        if path == "calendar" {
            return Ok(json!({"days":self.shelf.days}));
        }
        if path == "state" {
            return Ok(self.state());
        }
        if path == "import" {
            return self.import(b);
        }
        if path == "control" {
            let n = b["n"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0);
            self.control(b["action"].as_str().unwrap_or(""), n)?;
            return Ok(self.state());
        }
        if path == "style" {
            let s: Style =
                serde_json::from_value(b["style"].clone()).map_err(|_| "Check preferences")?;
            let large = match b.get("large_buttons") {
                Some(v) => v.as_bool().ok_or("Check button size")?,
                None => self.shelf.large_buttons,
            };
            self.save_preferences(s, false, large)?;
            return Ok(json!({}));
        }
        if path == "goals" {
            let mut next = self.shelf.clone();
            next.minutes = b["minutes"]
                .as_u64()
                .filter(|n| *n <= 1440)
                .ok_or("Invalid daily goal")? as u16;
            next.books_goal = b["books"]
                .as_u64()
                .filter(|n| *n <= 500)
                .ok_or("Invalid reading goal")? as u16;
            if let Some(days) = b.get("days") {
                let imported: Days =
                    serde_json::from_value(days.clone()).map_err(|_| "Invalid calendar")?;
                for (k, v) in imported {
                    if k > 50000 || v > 1_000_000_000 {
                        return Err("Invalid calendar entry".into());
                    }
                    let d = next.days.entry(k).or_default();
                    *d = (*d).max(v)
                }
                if next.days.len() > 730 {
                    return Err("Calendar too large".into());
                }
            }
            self.commit(next)?;
            return Ok(json!({}));
        }
        let id = id(b)?;
        let index = self
            .shelf
            .books
            .iter()
            .position(|v| v.id == id)
            .ok_or("Unknown book")?;
        let book = &self.shelf.books[index];
        match path {
            "meta" => {
                let meta: Meta =
                    serde_json::from_value(b["meta"].clone()).map_err(|_| "Check book details")?;
                meta.validate()?;
                let title = b["title"].as_str().unwrap_or(&book.title).trim();
                if title.is_empty() || title.len() > 160 || title.chars().any(char::is_control) {
                    return Err("Check title (160 bytes maximum)".into());
                }
                let mut next = self.shelf.clone();
                let entry = &mut next.books[index];
                if meta.status == 2 && entry.meta.status != 2 {
                    entry.stats.finished = Some(self.day())
                }
                entry.meta = meta;
                entry.title = title.into();
                if let Some(x) = b.get("restore") {
                    let pos = x["pos"]
                        .as_u64()
                        .filter(|p| *p <= LIMIT as u64)
                        .ok_or("Invalid position")? as u32;
                    let text = self.read_book(id)?;
                    if !text.is_char_boundary(pos as usize) {
                        return Err("Invalid book offset".into());
                    }
                    entry.pos = pos;
                    entry.stats = serde_json::from_value(x["stats"].clone())
                        .map_err(|_| "Invalid statistics")?;
                    entry.stats.total = text.split_whitespace().count() as u32;
                }
                self.commit(next)?;
                if self.shelf.active == Some(id) {
                    self.reflow()
                }
            }
            "contents" => return Ok(json!({"chapters":self.toc(id)})),
            "chapters" => {
                let chapters: Chapters = serde_json::from_value(b["chapters"].clone())
                    .map_err(|_| "Invalid contents")?;
                let text = self.read_book(id)?;
                if chapters.len() > 256
                    || chapters.iter().any(|(a, s)| {
                        *a >= text.len()
                            || !text.is_char_boundary(*a)
                            || s.len() > 128
                            || s.chars().any(char::is_control)
                    })
                    || chapters.windows(2).any(|w| w[1].0 <= w[0].0)
                {
                    return Err("Check chapter names and offsets".into());
                }
                let data = serde_json::to_vec(&chapters).map_err(|_| "Invalid contents")?;
                if data.len() > 20000 {
                    return Err("Contents too long".into());
                }
                fs::write(self.asset(id, "toc"), data).map_err(disk)?;
                if self.shelf.active == Some(id) {
                    self.chapters = chapters;
                    self.reflow();
                    self.revision += 1
                }
            }
            "export" => {
                let start = offset(b)?;
                if id <= 2 || start >= book.bytes {
                    return Err("Invalid book range".into());
                }
                let mut f = fs::File::open(self.file(id)).map_err(disk)?;
                f.seek(SeekFrom::Start(start as u64)).map_err(disk)?;
                let mut buf = vec![0; (book.bytes - start).min(6144)];
                f.read_exact(&mut buf).map_err(disk)?;
                return Ok(json!({"data":bytes_hex(&buf)}));
            }
            "image" => {
                if fs::metadata(self.asset(id, "rgb")).map_err(disk)?.len() != COVER as u64 {
                    return Err("Incomplete cover".into());
                }
                let pixels = fs::read(self.asset(id, "rgb")).map_err(disk)?;
                if pixels.len() != COVER {
                    return Err("Incomplete cover".into());
                }
                return Ok(json!({"pixels":bytes_hex(&pixels)}));
            }
            "cover" => {
                let pixels = hex(b["pixels"].as_str().ok_or("Missing pixels")?)?;
                if pixels.len() != COVER {
                    return Err("Expected an 80 × 112 cover".into());
                }
                let mut next = self.shelf.clone();
                next.books[index].cover = true;
                fs::write(self.asset(id, "rgb"), pixels).map_err(disk)?;
                self.commit(next)?;
            }
            _ => return Err("Unknown library action".into()),
        }
        Ok(json!({}))
    }
}
