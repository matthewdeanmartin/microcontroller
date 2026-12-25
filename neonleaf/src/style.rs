use super::*;
pub const FIELDS: [(&str, &[&str]); 16] = [
    ("Type size", &["Small", "Medium", "Large", "Tiny"]),
    (
        "Colors",
        &["Night", "Paper", "Amber", "Phosphor", "Sepia", "Midnight"],
    ),
    (
        "Typeface",
        &[
            "Lora",
            "Atkinson",
            "Plex Mono",
            "Lexend",
            "Andika",
            "Alegreya",
        ],
    ),
    ("Margins", &["Normal", "Narrow", "Wide"]),
    ("Lines", &["Normal", "Tight", "Loose"]),
    ("Paragraphs", &["Normal", "Airy", "Compact"]),
    ("Tracking", &["Normal", "Wide", "Wider"]),
    ("Bold starts", &["Off", "On"]),
    ("Orientation", &["Portrait", "Auto", "Left", "Right"]),
    ("Full screen", &["Off", "On"]),
    ("Page taps", &["Standard", "Reverse"]),
    ("Swipe", &["Turn pages", "Off", "Chapters"]),
    ("Hold", &["Settings", "Contents", "Shelf", "Off"]),
    (
        "Double tap",
        &["Off", "Full screen", "Contents", "Settings"],
    ),
    ("Progress", &["Book", "Chapter", "Off"]),
    ("Idle screen", &["Daily", "Tide clock"]),
];
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub struct Style(pub [usize; 16]);
// FIELDS defines the wire order. Only use the four built-in faces so each
// preset can be applied offline even on a newly commissioned reader.
#[derive(Serialize)]
pub struct Persona {
    pub name: &'static str,
    pub hint: &'static str,
    pub about: &'static str,
    pub style: Style,
}
pub const PERSONAS: [Persona; 8] = [
    Persona {
        name: "Ants",
        hint: "Tiny type",
        about: "14 px Lora, narrow margins and compact paragraphs. Fit more on each page.",
        style: Style([3, 1, 0, 1, 1, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]),
    },
    Persona {
        name: "Hawk",
        hint: "Large type",
        about: "24 px Atkinson with open spacing, high contrast and automatic rotation.",
        style: Style([2, 1, 1, 1, 2, 1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0]),
    },
    Persona {
        name: "Owl",
        hint: "Low light",
        about: "Warm amber on black, generous lines, full screen and no progress bar.",
        style: Style([1, 2, 0, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 2, 1]),
    },
    Persona {
        name: "Paperback",
        hint: "Classic",
        about: "Sepia paper and Lora with wide margins. Hold for the contents.",
        style: Style([1, 4, 0, 2, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0]),
    },
    Persona {
        name: "Terminal",
        hint: "Green mono",
        about: "Green Plex Mono for code and manuals. Rotate to fit longer lines.",
        style: Style([0, 3, 2, 1, 1, 2, 0, 0, 1, 0, 0, 0, 1, 1, 1, 1]),
    },
    Persona {
        name: "Skimmer",
        hint: "Bold starts",
        about: "Lexend with bold word starts. Swipe between chapters, tap to turn pages.",
        style: Style([0, 1, 3, 0, 0, 2, 0, 1, 0, 0, 0, 2, 1, 0, 1, 0]),
    },
    Persona {
        name: "Voyager",
        hint: "Hands off",
        about: "Auto-rotating night pages with page swipes disabled to avoid accidental turns.",
        style: Style([1, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0, 0, 0]),
    },
    Persona {
        name: "Southpaw",
        hint: "Left thumb",
        about: "Tap the left side to advance. Midnight colors and a double tap for contents.",
        style: Style([1, 5, 3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 1, 0]),
    },
];
// Outside the range of numbered settings pages, even with three rows.
pub const PRESETS: usize = FIELDS.len();

/// Share the exact row boundaries between the panel and touch handling.
#[derive(Clone, Copy)]
pub(crate) struct Controls {
    pub rows: usize,
    pub top: usize,
    pub step: usize,
}
impl Controls {
    pub fn bottom(self) -> usize {
        self.top + self.rows * self.step
    }
    pub fn row(self, y: usize) -> Option<usize> {
        let row = y.checked_sub(self.top)? / self.step;
        (row < self.rows).then_some(row)
    }
}
impl Default for Style {
    fn default() -> Self {
        Self([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    }
}
impl Style {
    pub fn valid(&self) -> bool {
        FIELDS
            .iter()
            .enumerate()
            .all(|(i, (_, a))| self.0[i] < a.len())
    }
    pub fn font(self) -> usize {
        self.0[2] * 4 + (self.0[0] + 1) % 4
    }
    pub fn height(self) -> i32 {
        [23, 26, 32, 19][self.0[0]] + [0, -2, 4][self.0[4]]
    }
    pub fn margin(self) -> i32 {
        [12, 6, 21][self.0[3]]
    }
    pub fn palette(self) -> (u32, u32, u32) {
        [
            (0x0e1321, 0xfbf2d9, 0x66ffcd),
            (0xfff9e9, 0x241e1d, 0x005d56),
            (0x160e05, 0xffbe52, 0xf58b42),
            (0x03150f, 0x97ff99, 0x23cd88),
            (0xf2dfb6, 0x442d1b, 0x96451e),
            (0x1d1436, 0xeedfff, 0xc396ff),
        ][self.0[1]]
    }
}
#[derive(Clone, Copy)]
pub struct Layout {
    pub style: Style,
    pub rot: usize,
    pub full: bool,
    pub large: bool,
}
impl Layout {
    pub fn width(self) -> i32 {
        if self.rot == 0 {
            240
        } else {
            320
        }
    }
    pub fn height(self) -> i32 {
        if self.rot == 0 {
            320
        } else {
            240
        }
    }
    pub fn top(self) -> i32 {
        if self.full {
            4
        } else if self.large {
            54
        } else {
            36
        }
    }
    pub fn bottom(self) -> i32 {
        self.height() - self.top()
    }
}
impl Reader {
    pub(crate) fn controls(&self) -> Controls {
        if self.shelf.large_buttons {
            Controls {
                rows: 3,
                top: 58,
                step: 68,
            }
        } else {
            Controls {
                rows: 4,
                top: 48,
                step: 56,
            }
        }
    }
    pub(crate) fn style(&self) -> Style {
        self.book()
            .and_then(|b| b.meta.profile)
            .unwrap_or(self.shelf.style)
    }
    pub(crate) fn layout(&self) -> Layout {
        let style = self.style();
        let rot = match style.0[8] {
            0 => 0,
            1 => self.auto_rot,
            x => x - 1,
        };
        Layout {
            style,
            rot,
            full: style.0[9] == 1 && !self.chrome,
            large: self.shelf.large_buttons,
        }
    }
    pub(crate) fn save_style(&mut self, style: Style, personal: bool) -> Result<()> {
        self.save_preferences(style, personal, self.shelf.large_buttons)
    }
    pub(crate) fn save_preferences(
        &mut self,
        style: Style,
        personal: bool,
        large: bool,
    ) -> Result<()> {
        if !style.valid() || (style.0[2] >= 4 && !crate::r#type::installed()[style.0[2] - 4]) {
            return Err("Unsupported display choice".into());
        }
        let mut next = self.shelf.clone();
        if personal {
            next.books
                .iter_mut()
                .find(|b| Some(b.id) == next.active)
                .ok_or("Open a book first")?
                .meta
                .profile = Some(style)
        } else {
            next.style = style;
            next.dark = style.0[1] == 0;
            next.size = style.0[0] + 1;
        }
        let resized = large != next.large_buttons;
        next.large_buttons = large;
        self.commit(next)?;
        if resized {
            let rows = self.controls().rows;
            self.first = self.first / rows * rows;
            self.settings = self.settings.map(|_| 0);
            if self.toc_page.is_some() {
                self.toc_page = Some(self.section() / rows);
            }
        }
        self.chrome = false;
        self.reflow();
        Ok(())
    }
    pub(crate) fn settings_tap(&mut self, x: usize, y: usize) {
        let page = self.settings.unwrap();
        if page == PRESETS {
            self.settings = Some(0);
            if (44..284).contains(&y) {
                let idx = (y - 44) / 60 * 2 + usize::from(x >= 120);
                if let Err(e) = self.save_style(PERSONAS[idx].style, false) {
                    self.error = Some(e)
                }
            }
            return;
        }
        let grid = self.controls();
        if y < grid.top {
            if x < 80 && self.book().is_some() && self.layout().full {
                self.home_hint = Some(Instant::now());
            }
            self.settings = match x {
                0..80 => None,
                80..160 => {
                    self.home();
                    None
                }
                _ => Some(PRESETS),
            };
            self.tide.wake();
            return;
        }
        let Some(row) = grid.row(y) else {
            if (72..168).contains(&x) {
                if let Err(e) =
                    self.save_preferences(self.shelf.style, false, !self.shelf.large_buttons)
                {
                    self.error = Some(e);
                }
            } else {
                let pages = FIELDS.len().div_ceil(grid.rows);
                self.settings = Some((page + if x < 72 { pages - 1 } else { 1 }) % pages);
            }
            return;
        };
        let i = page * grid.rows + row;
        if i >= FIELDS.len() {
            return;
        }
        let mut style = self.shelf.style;
        style.0[i] = (style.0[i] + 1) % FIELDS[i].1.len();
        if i == 2 {
            while style.0[2] >= 4 && !crate::r#type::installed()[style.0[2] - 4] {
                style.0[2] = (style.0[2] + 1) % FIELDS[2].1.len();
            }
        }
        if let Err(e) = self.save_style(style, false) {
            self.error = Some(e)
        }
    }
}
