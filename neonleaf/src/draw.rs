use super::{
    r#type::{short, width, Canvas},
    Reader,
};
const NIGHT: u32 = 0x0e1321;
const WHITE: u32 = 0xfbf2d9;
const MINT: u32 = 0x66ffcd;
const PINK: u32 = 0xff7395;
const FAINT: u32 = 0xa7b4ca;
const PLATE: u32 = 0x1b2538;
fn shelf_line(author: &str, resume: bool) -> (String, i32, &'static str) {
    let action = if resume { "Resume  >" } else { "Open  >" };
    let x = 220 - width(action, 0);
    // Gutenberg supplies "Family, Given, YYYY-YYYY". Shorten only the
    // display string, leaving the original entry available in Details.
    let mut parts = author.split(',').map(str::trim);
    let display;
    let author = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(last), Some(first), Some(years), None)
            if !last.is_empty()
                && !first.is_empty()
                && years.split_once('-').is_some_and(|(a, b)| {
                    [a, b]
                        .iter()
                        .all(|part| part.len() == 4 && part.bytes().all(|c| c.is_ascii_digit()))
                }) =>
        {
            display = format!("{first} {last}");
            &display
        }
        _ => author,
    };
    (short(author, 0, x - 23 - 10), x, action)
}

impl Reader {
    pub fn frame(&self) -> Vec<u8> {
        if let Some((kind, _)) = self.notice {
            let mut c = Canvas::new(NIGHT);
            let (title, detail, subline, color) = match kind {
                "T3" => (
                    "Alarm sound",
                    "Two groups of three beeps",
                    "Possible smoke alarm",
                    PINK,
                ),
                "DONE" => ("Time is up", "Your timer has finished.", "", MINT),
                "PING" => ("Hello, Matt", "Voice command received.", "", MINT),
                _ => ("Test only", "Notification check", "No alarm reported", MINT),
            };
            c.rect(14, 30, 212, 3, color);
            c.text(14, 62, "KIKIMIMI    /    P4", 0, color, NIGHT);
            c.text(14, 119, &short(title, 2, 212), 2, WHITE, NIGHT);
            c.text(14, 159, &short(detail, 0, 212), 0, WHITE, NIGHT);
            c.text(14, 182, &short(subline, 0, 212), 0, color, NIGHT);
            c.text(14, 277, "Tap to dismiss", 1, FAINT, NIGHT);
            return c.0;
        }
        if self.tide.active {
            if self.cover_image.len() == crate::library::COVER {
                let mut c = Canvas::new(NIGHT);
                for (i, &v) in self.cover_image.iter().enumerate() {
                    let v = u32::from(v);
                    let color = (((v >> 5) * 255 / 7) << 16)
                        | ((((v >> 2) & 7) * 255 / 7) << 8)
                        | ((v & 3) * 255 / 3);
                    c.rect((i % 80) as i32 * 3, (i / 80) as i32 * 3 - 8, 3, 3, color)
                }
                return c.0;
            }
            return self.tide.render();
        }
        let mut c = Canvas::new(NIGHT);
        if let Some(message) = &self.error {
            c.text(12, 70, "Neonleaf", 2, PINK, NIGHT);
            c.text(12, 124, &short(message, 0, 212), 0, WHITE, NIGHT);
            c.text(12, 250, "Tap to dismiss", 1, MINT, NIGHT);
        } else if let Some(menu) = self.devices {
            match menu {
                super::Devices::List => {
                    c.text(12, 28, "Trusted devices", 2, MINT, NIGHT);
                    if self.trust.names().is_empty() {
                        c.text(12, 86, "No saved browsers", 1, FAINT, NIGHT);
                    }
                    for (i, (number, name)) in self.trust.names().iter().enumerate() {
                        let y = 42 + 37 * i as i32;
                        c.rect(8, y, 224, 34, PLATE);
                        c.text(15, y + 22, &number.to_string(), 0, MINT, PLATE);
                        c.text(36, y + 22, &short(name, 0, 172), 0, WHITE, PLATE);
                        c.text(216, y + 22, ">", 0, PINK, PLATE);
                    }
                    c.text(12, 301, "Done", 1, WHITE, NIGHT);
                    c.rect(106, 272, 126, 42, PLATE);
                    c.text(123, 299, "Forget all", 1, PINK, PLATE);
                }
                super::Devices::Confirm(slot) => {
                    c.text(12, 42, "Forget access?", 2, PINK, NIGHT);
                    let label = slot
                        .and_then(|id| self.trust.names().iter().find(|(n, _)| *n == id))
                        .map_or("All devices", |(_, name)| name.as_str());
                    c.text(12, 100, &short(label, 1, 212), 1, WHITE, NIGHT);
                    c.text(12, 146, "A new code will be needed", 0, FAINT, NIGHT);
                    c.text(12, 168, "to reconnect. Your books", 0, FAINT, NIGHT);
                    c.text(12, 190, "will stay on the reader.", 0, FAINT, NIGHT);
                    c.text(16, 278, "Cancel", 1, WHITE, NIGHT);
                    c.rect(116, 246, 116, 50, PINK);
                    c.text(146, 278, "Forget", 1, NIGHT, PINK);
                }
            }
        } else if let Some((code, ..)) = &self.pairing {
            let direct = self.hotspot.key.is_some();
            if let Some(pass) = &self.hotspot.key {
                c.text(
                    12,
                    21,
                    if self.hotspot.online {
                        "READER HOTSPOT"
                    } else {
                        "STARTING…"
                    },
                    0,
                    MINT,
                    NIGHT,
                );
                c.text(12, 49, crate::direct::SSID, 2, WHITE, NIGHT);
                c.text(12, 71, "Wi-Fi password", 0, FAINT, NIGHT);
                c.text(12, 94, pass, 1, WHITE, NIGHT);
                c.text(12, 118, "https://192.168.4.1", 0, MINT, NIGHT);
            } else {
                c.text(12, 22, "HOME WI-FI", 0, MINT, NIGHT);
                c.text(12, 53, "neonleaf.local", 2, WHITE, NIGHT);
                c.text(12, 78, "Open over HTTPS or Shoji", 0, FAINT, NIGHT);
                c.text(
                    12,
                    111,
                    self.address.as_deref().unwrap_or("Offline · trying Wi-Fi"),
                    1,
                    if self.address.is_some() { MINT } else { PINK },
                    NIGHT,
                );
            }
            c.rect(10, 130, 220, 60, PLATE);
            c.text(17, 155, "Pair code", 0, FAINT, PLATE);
            c.text(17, 176, "3 minutes", 0, FAINT, PLATE);
            c.text(112, 171, code, 3, MINT, PLATE);
            c.rect(10, 200, 220, 45, if direct { PINK } else { MINT });
            let label = if direct {
                format!("Stop hotspot · {} min", self.hotspot.last_minute.max(1))
            } else {
                "Start hotspot · 15 min".into()
            };
            c.text(
                120 - width(&label, 1) / 2,
                229,
                &label,
                1,
                NIGHT,
                if direct { PINK } else { MINT },
            );
            c.text(14, 287, "Cancel", 1, PINK, NIGHT);
            c.rect(102, 254, 126, 51, PLATE);
            c.text(
                116,
                286,
                &format!("Devices ({})", self.trust.names().len()),
                1,
                MINT,
                PLATE,
            );
        } else if self.settings == Some(crate::style::PRESETS) {
            c.text(10, 28, "< Reading presets", 2, MINT, NIGHT);
            for (i, p) in crate::style::PERSONAS.iter().enumerate() {
                let (x, y) = (7 + (i % 2) as i32 * 115, 46 + (i / 2) as i32 * 60);
                let selected = p.style == self.shelf.style;
                let (bg, fg, accent) = p.style.palette();
                c.rect(x, y, 110, 55, bg);
                c.rect(
                    x,
                    y,
                    110,
                    if selected { 4 } else { 1 },
                    if selected { PINK } else { accent },
                );
                c.text(x + 6, y + 24, p.name, 1, fg, bg);
                c.text(x + 6, y + 45, p.hint, 0, accent, bg);
            }
            c.text(10, 307, "Tap to apply globally", 0, FAINT, NIGHT);
        } else if self.settings.is_some() || self.toc_page.is_some() {
            let p = self.settings.or(self.toc_page).unwrap();
            let menu = self.settings.is_some();
            let grid = self.controls();
            let top = grid.top as i32;
            let bottom = grid.bottom() as i32;
            let count = if menu {
                crate::style::FIELDS.len()
            } else {
                self.chapters.len()
            }
            .div_ceil(grid.rows);
            let head = if menu {
                ["Done", "Home", "Presets"]
            } else {
                ["Back", "Chapters", "Home"]
            };
            for (i, label) in head.iter().enumerate() {
                let x = i as i32 * 80;
                c.rect(x + 3, 4, 74, top - 8, PLATE);
                let size = usize::from(self.shelf.large_buttons && width(label, 1) <= 68);
                c.text(
                    x + 40 - width(label, size) / 2,
                    top / 2 + 5,
                    label,
                    size,
                    MINT,
                    PLATE,
                );
            }
            for row in 0..grid.rows {
                let i = p * grid.rows + row;
                let y = top + row as i32 * grid.step as i32;
                let (name, value) = if menu {
                    let Some(&(label, opts)) = crate::style::FIELDS.get(i) else {
                        break;
                    };
                    (label.to_string(), opts[self.shelf.style.0[i]].to_string())
                } else if let Some((_, title)) = self.chapters.get(i) {
                    (format!("Chapter {}", i + 1), title.clone())
                } else {
                    break;
                };
                let middle = y + grid.step as i32 / 2;
                c.rect(8, y + 2, 224, grid.step as i32 - 4, PLATE);
                c.text(17, middle - 7, &name, 0, FAINT, PLATE);
                c.text(17, middle + 15, &short(&value, 1, 204), 1, WHITE, PLATE);
            }
            let mid = (bottom + 320) / 2;
            c.text(9, mid + 5, "< Prev", 1, MINT, NIGHT);
            c.text(173, mid + 5, "Next >", 1, MINT, NIGHT);
            if menu {
                let size = if self.shelf.large_buttons {
                    "Large"
                } else {
                    "Standard"
                };
                c.rect(72, bottom + 2, 96, 320 - bottom - 4, PLATE);
                c.text(
                    120 - width("Buttons", 0) / 2,
                    mid - 3,
                    "Buttons",
                    0,
                    FAINT,
                    PLATE,
                );
                c.text(120 - width(size, 0) / 2, mid + 14, size, 0, MINT, PLATE);
                for i in 0..count {
                    c.rect(
                        120 - (count as i32 * 10) / 2 + i as i32 * 10,
                        bottom - 3,
                        7,
                        2,
                        if i == p { MINT } else { FAINT },
                    );
                }
            } else {
                let page = format!("{} / {count}", p + 1);
                c.text(120 - width(&page, 0) / 2, mid + 5, &page, 0, FAINT, NIGHT);
            }
        } else if self.jump {
            c.text(12, 29, "Jump to page", 1, WHITE, NIGHT);
            c.rect(160, 2, 76, 38, PLATE);
            c.text(174, 27, "Home", 1, MINT, PLATE);
            for i in 0..10 {
                let x = 8 + i % 2 * 116;
                let y = 44 + i / 2 * 48;
                c.rect(x, y, 108, 43, PLATE);
                let label = (1 + (self.pages.len() - 1) * i as usize / 9).to_string();
                c.text(
                    x + 54 - width(&label, 1) / 2,
                    y + 28,
                    &label,
                    1,
                    WHITE,
                    PLATE,
                );
            }
            c.text(12, 307, "Cancel", 1, PINK, NIGHT)
        } else if self.book().is_some() {
            let l = self.layout();
            let (bg, fg, accent) = l.style.palette();
            let w = l.width();
            let h = l.height();
            c.1 = w;
            c.rect(0, 0, w, h, bg);
            if !l.full {
                let middle = if self.chapters.is_empty() {
                    "Jump"
                } else {
                    "Chapters"
                };
                for (i, label) in ["Home", middle, "Setup"].iter().enumerate() {
                    let x = i as i32 * (w / 3);
                    let size = usize::from(l.large && width(label, 1) <= w / 3 - 8);
                    let (ink, paper) = if i == 0 { (bg, accent) } else { (accent, bg) };
                    c.rect(x + 3, 3, w / 3 - 6, l.top() - 7, paper);
                    c.text(
                        x + (w / 3 - width(label, size)) / 2,
                        l.top() / 2 + 5,
                        label,
                        size,
                        ink,
                        paper,
                    );
                }
                c.rect(0, l.top() - 2, w, 1, accent);
                let base = h - l.top() / 2 + 5;
                c.text(18, base, "Aa", 1, accent, bg);
                let number = format!("{} / {}", self.page + 1, self.pages.len());
                c.text((w - width(&number, 0)) / 2, base, &number, 0, fg, bg);
                let label = if l.style.0[1] == 0 { "Paper" } else { "Night" };
                let size = usize::from(l.large);
                c.text(
                    w - 33 - width(label, size) / 2,
                    base,
                    label,
                    size,
                    accent,
                    bg,
                );
            }
            if l.style.0[14] != 2 {
                let (start, end) = if l.style.0[14] == 1 && !self.chapters.is_empty() {
                    let i = self.section();
                    let page = |i| {
                        self.chapters
                            .get(i)
                            .map_or(self.pages.len(), |p: &(usize, String)| {
                                self.pages.partition_point(|v| (*v as usize) < p.0)
                            })
                    };
                    (page(i).min(self.page), page(i + 1))
                } else {
                    (0, self.pages.len())
                };
                let y = if l.full { h - 2 } else { l.bottom() };
                c.rect(
                    0,
                    y,
                    ((self.page + 1 - start) * w as usize / (end - start).max(1)).max(2) as i32,
                    2,
                    accent,
                )
            }
            c.body(l, self.page_text(self.pages[self.page] as usize), fg, bg);
            if l.full && self.home_hint.is_some() {
                let hint = "Swipe down for Home";
                c.rect(0, h - 34, w, 34, accent);
                c.text((w - width(hint, 1)) / 2, h - 11, hint, 1, bg, accent);
            }
            return c.rotated(l.rot);
        } else {
            for i in 0..4 {
                c.rect(
                    12 + i * 4,
                    18 - i * 2,
                    3,
                    18 + i * 2,
                    if i == 3 { PINK } else { MINT },
                )
            }
            let grid = self.controls();
            let top = grid.top as i32;
            let bottom = grid.bottom() as i32;
            c.text(37, top / 2 + 7, "Settings", 2, WHITE, NIGHT);
            c.text(172, top / 2 + 6, "Clock", 1, MINT, NIGHT);
            for (i, b) in self
                .shelf
                .books
                .iter()
                .skip(self.first)
                .take(grid.rows)
                .enumerate()
            {
                let y = top + i as i32 * grid.step as i32 + 2;
                let height = grid.step as i32 - 5;
                let accent = [MINT, PINK, 0xffcc67, 0xa4a3ff][i];
                c.rect(10, y, 220, height, PLATE);
                c.rect(10, y, 4, height, accent);
                let title_size = if self.shelf.large_buttons { 2 } else { 1 };
                c.text(
                    23,
                    y + height / 2 - 3,
                    &short(&b.title, title_size, 197),
                    title_size,
                    WHITE,
                    PLATE,
                );
                let tag = match b.id {
                    1 => "FICTION".into(),
                    2 => "MANUAL".into(),
                    _ => format!("{} KiB", b.bytes.div_ceil(1024)),
                };
                let (author, x, action) = shelf_line(
                    if b.meta.author.is_empty() {
                        &tag
                    } else {
                        &b.meta.author
                    },
                    b.pos != 0,
                );
                c.text(23, y + height - 9, &author, 0, accent, PLATE);
                c.text(x, y + height - 9, action, 0, FAINT, PLATE);
            }
            let count = format!(
                "{} books   /   {}",
                self.shelf.books.len(),
                if self.address.is_some() {
                    "Wi-Fi online"
                } else {
                    "Offline · USB"
                }
            );
            if self.shelf.books.len() - self.first < grid.rows {
                c.text(13, bottom - 22, &short(&count, 0, 214), 0, FAINT, NIGHT);
            }
            let mid = (bottom + 320) / 2;
            c.rect(68, bottom + 4, 104, 320 - bottom - 8, MINT);
            c.rect(
                68,
                bottom + 4,
                5,
                320 - bottom - 8,
                if self.address.is_some() {
                    0x35c49a
                } else {
                    PINK
                },
            );
            c.text(86, mid + 6, "Connect", 1, NIGHT, MINT);
            if self.first > 0 {
                c.text(9, mid + 5, "< Prev", 0, WHITE, NIGHT)
            }
            if self.first + grid.rows < self.shelf.books.len() {
                c.text(182, mid + 5, "Next >", 0, WHITE, NIGHT)
            }
        }
        c.0
    }
}

#[test]
fn author_and_action_never_collide() {
    assert_eq!(
        shelf_line("Austen, Jane, 1775-1817", false).0,
        "Jane Austen"
    );
    for resume in [false, true] {
        for input in ["Austen, Jane, 1775-1817", "WWWWWWWWWWWWWWWWWW", "MANUAL"] {
            let (author, x, action) = shelf_line(input, resume);
            assert!(23 + width(&author, 0) + 10 <= x);
            assert_eq!(x + width(action, 0), 220);
        }
    }
}
