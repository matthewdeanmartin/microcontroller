use super::*;
impl Reader {
    pub(crate) fn home(&mut self) {
        if let Err(e) = self.control("shelf", 0) {
            self.error = Some(e)
        }
    }
    pub(crate) fn logical(&self, x: usize, y: usize) -> (usize, usize) {
        if self.book().is_none() || self.jump || self.pairing.is_some() || self.devices.is_some() {
            return (x, y);
        }
        match self.layout().rot {
            1 => (y, 239 - x),
            2 => (319 - y, x),
            _ => (x, y),
        }
    }
    pub(crate) fn handle_menu(&mut self, x: usize, y: usize) -> bool {
        if self.settings.is_some() {
            self.settings_tap(x, y);
            return true;
        }
        if let Some(p) = self.toc_page.take() {
            let grid = self.controls();
            if y < grid.top {
                if x >= 160 {
                    self.home();
                }
            } else if let Some(row) = grid.row(y) {
                let i = p * grid.rows + row;
                if i < self.chapters.len() {
                    if let Err(e) = self.jump_chapter(i) {
                        self.error = Some(e)
                    }
                } else {
                    self.toc_page = Some(p);
                }
            } else {
                self.toc_page = Some(if x < 120 {
                    p.saturating_sub(1)
                } else {
                    (p + 1).min(self.chapters.len().saturating_sub(1) / grid.rows)
                })
            }
            return true;
        }
        false
    }
    pub(crate) fn orient(&mut self, [x, y, _]: [i16; 3]) {
        if self.book().is_none() || self.style().0[8] != 1 || self.tide.active {
            return;
        }
        let (a, b) = (x.unsigned_abs(), y.unsigned_abs());
        let r = if b > 5000 && b > a + 1000 {
            if y > 0 {
                1
            } else {
                2
            }
        } else if a > 5000 && a > b + 1000 {
            0
        } else {
            return;
        };
        if r != self.auto_rot {
            self.auto_rot = r;
            self.reflow();
            self.revision += 1
        }
    }
    pub fn gesture(&mut self, from: (usize, usize), to: (usize, usize), ms: u128) {
        if self.tide.active
            || self.book().is_none()
            || self.jump
            || self.settings.is_some()
            || self.toc_page.is_some()
            || self.error.is_some()
            || self.notice.is_some()
            || self.pairing.is_some()
            || self.devices.is_some()
        {
            self.tap(from.0, from.1);
            return;
        }
        self.tide.wake();
        self.revision += 1;
        self.home_hint = None;
        let (a, y) = self.logical(from.0, from.1);
        let (b, end_y) = self.logical(to.0, to.1);
        // Reserve a deliberate downward stroke even with page swipes disabled.
        if end_y >= y + 84 && (end_y - y) > 2 * a.abs_diff(b) {
            self.home();
            return;
        }
        let s = self.style().0;
        if a.abs_diff(b) >= 42 {
            self.pending = None;
            let next = a > b;
            let result = match s[11] {
                0 => self.control(if next { "next" } else { "back" }, 0),
                2 if !self.chapters.is_empty() => self.jump_chapter(if next {
                    (self.section() + 1).min(self.chapters.len() - 1)
                } else {
                    self.section().saturating_sub(1)
                }),
                _ => Ok(()),
            };
            if let Err(e) = result {
                self.error = Some(e)
            }
            return;
        }
        // Toolbar taps are immediate even if double tap is bound in the text.
        let layout = self.layout();
        if !layout.full && (y < layout.top() as usize || y >= layout.bottom() as usize) {
            self.pending = None;
            self.tap(from.0, from.1);
            return;
        }
        if ms >= 530 {
            self.pending = None;
            match s[12] {
                0 => self.settings = Some(0),
                1 => self.contents_menu(),
                2 => {
                    if let Err(e) = self.control("shelf", 0) {
                        self.error = Some(e)
                    }
                }
                _ => {}
            }
            return;
        }
        if s[13] != 0 {
            if let Some((t, x, y)) = self.pending.take() {
                if t.elapsed().as_millis() <= 340
                    && x.abs_diff(from.0) < 40
                    && y.abs_diff(from.1) < 40
                {
                    match s[13] {
                        1 => {
                            let mut style = self.style();
                            style.0[9] ^= 1;
                            if let Err(e) = self.save_style(
                                style,
                                self.book().is_some_and(|b| b.meta.profile.is_some()),
                            ) {
                                self.error = Some(e)
                            }
                        }
                        2 => self.contents_menu(),
                        _ => self.settings = Some(0),
                    }
                    return;
                }
                self.tap(x, y);
            }
            self.pending = Some((Instant::now(), from.0, from.1))
        } else {
            self.tap(from.0, from.1)
        }
    }
    pub(crate) fn contents_menu(&mut self) {
        if self.chapters.is_empty() {
            self.jump = true
        } else {
            self.toc_page = Some(self.section() / self.controls().rows)
        }
    }
    pub(crate) fn cover_day(&self, day: u64) -> bool {
        self.tide.active
            && !self.force_clock
            && self.shelf.style.0[15] == 0
            && day % 2 == 1
            && self.shelf.books.iter().filter(|b| b.cover).count() > 30
    }
    pub(crate) fn update_idle(&mut self) {
        if let Some((t, x, y)) = self.pending {
            if t.elapsed().as_millis() > 340 {
                self.pending = None;
                self.tap(x, y)
            }
        }
        if !self.tide.active {
            self.force_clock = false;
            self.cover_slot = None;
            self.cover_image.clear();
            return;
        }
        let day = self.day();
        if self.force_clock && self.forced_day != day {
            self.force_clock = false
        }
        if !self.cover_day(day) {
            self.cover_slot = None;
            self.cover_image.clear();
            return;
        }
        let slot = self.tide.now().unwrap_or_default() / 20;
        if self.cover_slot != Some(slot) {
            self.cover_slot = Some(slot);
            let ids: Vec<_> = self
                .shelf
                .books
                .iter()
                .filter(|b| b.cover)
                .map(|b| b.id)
                .collect();
            let id = ids[slot as usize % ids.len()];
            let path = self.asset(id, "rgb");
            self.cover_image =
                if fs::metadata(&path).is_ok_and(|m| m.len() == library::COVER as u64) {
                    fs::read(path).unwrap_or_default()
                } else {
                    vec![]
                };
            self.revision += 1
        }
    }
    // Only the original workstation may read private data over USB. Split messages
    // independently of the USB console FIFO and the browser request size.
    pub(crate) fn desk(&mut self, b: &Value) -> Result<Value> {
        #[cfg(target_os = "espidf")]
        let owner = include_str!("../.local/owner.sha256");
        #[cfg(not(target_os = "espidf"))]
        let owner = include_str!("../.local/sim-owner.sha256");
        let key = b["key"].as_str().ok_or("Missing key")?;
        if key.len() != 64 || format!("{:x}", Sha256::digest(key.as_bytes())) != owner {
            return Err("Wrong workstation".into());
        }
        if let Some(part) = b["part"].as_str() {
            if b["first"] == true {
                self.usb_in.clear();
                self.usb_ticket = random();
                self.usb_out.clear()
            } else if b["ticket"] != self.usb_ticket {
                return Err("USB request changed".into());
            }
            if self.usb_in.len() + part.len() > 24576 {
                return Err("USB request too large".into());
            }
            self.usb_in.push_str(part);
            if b["last"] != true {
                return Ok(json!({"ticket":self.usb_ticket}));
            }
            let v: Value = serde_json::from_str(&self.usb_in).map_err(|_| "Invalid request")?;
            self.usb_in.clear();
            let result = if v["path"] == "hotspot" {
                self.request_direct(v["body"]["enabled"].as_bool().ok_or("Use a boolean")?);
                json!({"requested":self.hotspot.key.is_some()})
            } else {
                self.library(v["path"].as_str().unwrap_or(""), &v["body"])?
            };
            self.usb_out = result.to_string();
        } else if b["ticket"] != self.usb_ticket {
            return Err("USB response changed".into());
        }
        let mut n = 2048.min(self.usb_out.len());
        while !self.usb_out.is_char_boundary(n) {
            n -= 1
        }
        let text = self.usb_out.drain(..n).collect::<String>();
        Ok(json!({"ticket":self.usb_ticket,"part":text,"more":!self.usb_out.is_empty()}))
    }
}
