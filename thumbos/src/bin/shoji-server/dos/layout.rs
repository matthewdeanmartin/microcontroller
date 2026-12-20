//! Adapt Shoji lists, actions, status, menus and dialogs to the available cells.
use super::{grid::*, *};
use Intent::{Cmd, Menu};
use grid::{BLACK, BLUE, GOLD, GRAY, RED, WHITE};

type Entry = (&'static str, Intent);
impl Desktop {
    pub(super) fn keys(&self, v: &View) -> [Entry; 10] {
        if self.login.is_some() {
            return [
                ("Help", Cmd("help")),
                ("Reread", Cmd("refresh")),
                ("Open", Cmd("open")),
                ("Info", Cmd("details")),
                ("Import", Cmd("upload")),
                ("Export", Cmd("download")),
                ("Root", Cmd("root")),
                ("Delete", Cmd("delete")),
                ("Find", Cmd("find")),
                ("Menu", Menu(0)),
            ];
        }
        let dual = self.era == Era::Commander;
        [
            ("Help", Cmd("help")),
            ("Reread", Cmd("refresh")),
            ("Open", Cmd("open")),
            ("Rename", Cmd("rename")),
            ("Copy", Cmd(if dual { "to_copy" } else { "copy" })),
            if dual {
                ("Move", Cmd("to_move"))
            } else {
                ("Paste", Cmd("paste"))
            },
            ("Mkdir", Cmd("mkdir")),
            if v.trash {
                ("Restore", Cmd("restore"))
            } else {
                ("Trash", Cmd("trash"))
            },
            ("Find", Cmd("find")),
            ("Menu", Menu(0)),
        ]
    }
    pub(super) fn entries(&self, m: usize, v: &View) -> Vec<Entry> {
        if self.login.is_some() {
            match m {
                0 => {
                    return vec![
                        ("Open          Enter", Cmd("open")),
                        ("Details       Space", Cmd("details")),
                        ("Import...        F5", Cmd("upload")),
                        ("Export...        F6", Cmd("download")),
                        ("Delete           F8", Cmd("delete")),
                        ("Manager website", Cmd("browser")),
                        ("File Manager Ctrl+N", Cmd("other")),
                        ("HouseMetrics Ctrl+M", Cmd("metrics")),
                    ];
                }
                1 => {
                    return vec![
                        ("Find             F9", Cmd("find")),
                        ("Clear filter", Cmd("clear")),
                    ];
                }
                2 => {
                    return vec![
                        ("Documents R:", Cmd("root")),
                        ("Refresh          F2", Cmd("refresh")),
                        ("Sign out", Cmd("logout")),
                    ];
                }
                _ => {}
            }
        }
        match m {
            0 => vec![
                ("Open          Enter", Cmd("open")),
                ("Details       Space", Cmd("details")),
                ("New folder       F7", Cmd("mkdir")),
                ("Import...", Cmd("upload")),
                ("Export...", Cmd("download")),
                ("Rename           F4", Cmd("rename")),
                self.keys(v)[7],
                ("Browser", Cmd("browser")),
                ("Documents    Ctrl+N", Cmd("other")),
                ("HouseMetrics Ctrl+M", Cmd("metrics")),
            ],
            1 => vec![
                ("Copy", Cmd("copy")),
                ("Cut", Cmd("cut")),
                ("Paste           Ins", Cmd("paste")),
            ],
            2 => {
                let mut items = vec![
                    (if v.disk.sd { "Drive D:" } else { "Drive S:" }, Cmd("root")),
                    ("Trash", Cmd("bin")),
                    ("Scan usage", Cmd("scan")),
                    (
                        if v.disk.read_only {
                            "Allow writes"
                        } else {
                            "Write protect"
                        },
                        Cmd("protect"),
                    ),
                    if v.disk.mounted {
                        ("Eject volume", Cmd("eject"))
                    } else {
                        ("Mount volume", Cmd("mount"))
                    },
                ];
                for action in &v.actions {
                    match action.op.as_str() {
                        "copy_sd" => items.push(("Copy to D:", Cmd("copy_sd"))),
                        "copy_flash" => items.push(("Copy to S:", Cmd("copy_flash"))),
                        "volume_sd" => items.push(("SD card (D:)", Cmd("volume_sd"))),
                        "volume_flash" => items.push(("Flash (S:)", Cmd("volume_flash"))),
                        _ => {}
                    }
                }
                items
            }
            3 => vec![
                ("Refresh          F2", Cmd("refresh")),
                ("Parent    Backspace", Cmd("up")),
                ("Find             F9", Cmd("find")),
                ("Clear filter", Cmd("clear")),
                ("Previous page", Cmd("prev")),
                ("Next page", Cmd("next")),
            ],
            4 => Era::ALL
                .into_iter()
                .map(|e| (e.id(), Intent::Style(e)))
                .collect(),
            _ => Mode::ALL
                .into_iter()
                .map(|m| (m.name(), Intent::Size(m)))
                .collect(),
        }
    }
    pub(super) fn draw_screen(&self, g: &mut Surface, v: &View) -> usize {
        let (w, h) = (g.w, g.h);
        let commander = self.era == Era::Commander;
        let turbo = self.era == Era::Turbo;
        let menu = if commander {
            (BLACK, CYAN)
        } else {
            (BLACK, GRAY)
        };
        g.fill(Area(0, 0, w, 1), ' ', menu);
        let mut x = 1;
        for (i, label) in MENUS.iter().enumerate() {
            let n = label.len() + 2;
            let ink = if self.dos.menu.is_some_and(|(m, _)| m == i) {
                (WHITE, BLACK)
            } else {
                menu
            };
            g.fill(Area(x, 0, n, 1), ' ', ink);
            g.text(x + 1, 0, n - 2, label, ink);
            g.text(
                x + 1,
                0,
                1,
                &label[..1],
                (if commander { WHITE } else { RED }, ink.1),
            );
            g.hit(Area(x, 0, n, 1), Menu(i));
            x += n;
        }
        let link = if self.login.is_some() {
            "remoteStorage"
        } else if v.disk.on_device {
            "P4"
        } else {
            "SIM"
        };
        let brand = format!("{}  {}  {}x{} ", self.era.id(), link, w, h);
        g.text(w - brand.len(), 0, brand.len(), &brand, menu);
        g.hit(Area(w - brand.len(), 0, brand.len(), 1), Menu(5));
        let area = Area(0, 1, w, h - 3);
        let selected = v.rows.get(index(v, &self.selected));
        let rows = if commander {
            let left = Area(0, 1, w / 2, h - 4);
            let right = Area(w / 2, 1, w - w / 2, h - 4);
            let (live, passive) = if self.dos.right {
                (right, left)
            } else {
                (left, right)
            };
            let other = self.dos.other.as_deref().unwrap_or(v);
            self.pane(g, passive, other, &self.dos.other_name, true);
            let n = self.pane(g, live, v, &self.selected, false);
            g.fill(Area(0, h - 3, w, 1), ' ', (GRAY, BLACK));
            let detail = selected
                .map(|f| {
                    format!(
                        "{}    {}",
                        f.name,
                        if f.folder {
                            "<DIR>".into()
                        } else {
                            bytes(f.bytes)
                        }
                    )
                })
                .unwrap_or_default();
            g.text(1, h - 3, w - 21, &detail, (WHITE, BLACK));
            g.text(w - 19, h - 3, 18, "Tab Switch panels", (AQUA, BLACK));
            g.hit(Area(w - 19, h - 3, 18, 1), Cmd("swap"));
            n
        } else if turbo {
            g.fill(area, '░', (CYAN, BLUE));
            let info = (w / 3).clamp(25, 40);
            let list = Area(1, 2, w - info - 5, h - 6);
            g.shadow(list);
            let n = self.pane(g, list, v, &self.selected, false);
            let card = Area(w - info - 2, 4, info, 13);
            g.shadow(card);
            g.border(card, "Inspector", (BLACK, GRAY), true);
            let x = card.0 + 2;
            let width = card.2 - 4;
            let values = [
                (
                    "Selection",
                    selected
                        .map(|f| f.name.clone())
                        .unwrap_or_else(|| "None".into()),
                ),
                (
                    "Size",
                    selected
                        .map(|f| {
                            if f.folder {
                                "Directory".into()
                            } else {
                                bytes(f.bytes)
                            }
                        })
                        .unwrap_or_default(),
                ),
                ("Free space", bytes(v.disk.free)),
                ("Volume", drive_state(v).to_owned()),
            ];
            for (i, (label, value)) in values.iter().enumerate() {
                g.text(x, 5 + i * 2, width, label, (RED, GRAY));
                g.text(x, 6 + i * 2, width, value, (BLUE, GRAY));
            }
            g.fill(Area(x + 1, 14, width, 1), ' ', (BLACK, DARK));
            g.fill(Area(x, 13, width, 1), ' ', (WHITE, CYAN));
            g.center(x, 13, width, "Drive options", (WHITE, CYAN));
            g.hit(Area(x, 13, width, 1), Menu(2));
            g.center(x, 15, width, "F1 Help", (BLACK, GRAY));
            g.hit(Area(x, 15, width, 1), Cmd("help"));
            n
        } else {
            let n = self.pane(g, Area(0, 1, w, h - 8), v, &self.selected, false);
            let y = h - 7;
            g.border(Area(0, y, w, 5), "Details", (GRAY, BLUE), false);
            g.text(
                2,
                y + 1,
                w - 4,
                &selected
                    .map(|f| {
                        format!(
                            "{}   {}",
                            if f.folder { "Directory" } else { "File" },
                            f.name
                        )
                    })
                    .unwrap_or_else(|| "No selection".into()),
                (WHITE, BLUE),
            );
            let free = format!(
                "{}  {} free of {}    {}",
                if self.login.is_some() {
                    "R:"
                } else if v.disk.sd {
                    "D:"
                } else {
                    "S:"
                },
                bytes(v.disk.free),
                bytes(v.disk.capacity),
                drive_state(v)
            );
            g.text(2, y + 2, w - 4, &free, (AQUA, BLUE));
            let used = 1. - (v.disk.free as f64 / v.disk.capacity.max(1) as f64);
            let blocks = (used * (w - 15) as f64).round() as usize;
            g.text(2, y + 3, 10, "Disk used", (GRAY, BLUE));
            g.fill(Area(12, y + 3, w - 15, 1), '░', (CYAN, BLUE));
            g.fill(Area(12, y + 3, blocks.min(w - 15), 1), '█', (AQUA, BLUE));
            g.hit(Area(1, y + 1, w - 2, 3), Menu(2));
            n
        };
        let status_ink = if commander {
            (GRAY, BLACK)
        } else if turbo {
            (BLACK, GRAY)
        } else {
            (BLACK, CYAN)
        };
        g.fill(Area(0, h - 2, w, 1), ' ', status_ink);
        let status = if self.busy {
            self.status.clone()
        } else if !v.clipboard.is_empty() {
            format!("{}    Ins Paste", v.clipboard)
        } else if !v.filter.is_empty() {
            format!("Filter: {}    View > Clear filter", v.filter)
        } else if !v.disk.scan.is_empty() && self.status == "Ready" {
            v.disk.scan.clone()
        } else if self.status != "Ready" {
            self.status.clone()
        } else {
            format!(
                "{} items  {} free  {}   Backspace Up",
                v.total,
                bytes(v.disk.free),
                drive_state(v)
            )
        };
        g.text(1, h - 2, w - 17, &status, status_ink);
        let pages = v.total.div_ceil(PAGE).max(1);
        g.center(
            w - 16,
            h - 2,
            16,
            &format!("< {}/{} >", v.page + 1, pages),
            status_ink,
        );
        g.hit(Area(w - 16, h - 2, 8, 1), Cmd("prev"));
        g.hit(Area(w - 8, h - 2, 8, 1), Cmd("next"));
        // Reserve a gap after every label, even with "Restore" at 80 columns.
        let keys = self.keys(v);
        let spare = w.saturating_sub(31 + keys.iter().map(|(s, _)| s.len()).sum::<usize>());
        let mut x = 0;
        for (i, (name, intent)) in keys.into_iter().enumerate() {
            let width = if commander {
                w * (i + 1) / 10 - x
            } else {
                name.len() + 3 + usize::from(i == 9) + spare * (i + 1) / 10 - spare * i / 10
            };
            let bg = if commander { CYAN } else { GRAY };
            let n = if commander {
                format!("{:>2}", i + 1)
            } else {
                format!("F{}", i + 1)
            };
            let key = if commander { (WHITE, BLACK) } else { (RED, bg) };
            g.fill(Area(x, h - 1, width, 1), ' ', (BLACK, bg));
            g.text(x, h - 1, n.len(), &n, key);
            let remaining = width - n.len();
            let label = if remaining < name.len() {
                "Rescue"
            } else {
                name
            };
            g.center(x + n.len(), h - 1, remaining, label, (BLACK, bg));
            g.hit(Area(x, h - 1, width, 1), intent);
            x += width;
        }
        rows
    }
    fn pane(&self, g: &mut Surface, a: Area, v: &View, name: &str, passive: bool) -> usize {
        let Area(x, y, w, h) = a;
        let dual = self.era == Era::Commander;
        let turbo = self.era == Era::Turbo;
        let ink = if dual { (AQUA, BLUE) } else { (WHITE, BLUE) };
        let path = if self.login.is_some() {
            format!("R:\\{}", v.breadcrumbs.join("\\"))
        } else if v.trash {
            "Trash".into()
        } else {
            format!(
                "{}:\\{}",
                if v.disk.sd { "D" } else { "S" },
                v.breadcrumbs.get(1..).unwrap_or_default().join("\\")
            )
        };
        let title = if dual {
            path
        } else {
            format!("{}  {}", if turbo { "Files" } else { "File Manager" }, path)
        };
        g.border(a, "", ink, dual || turbo);
        g.center(
            x + 3,
            y,
            w - 6,
            &format!(" {title} "),
            if dual && !passive { (BLACK, CYAN) } else { ink },
        );
        if passive {
            g.hit(a, Cmd("swap"));
        }
        if turbo {
            g.text(x + 1, y, 3, "[■]", (LIME, BLUE));
            g.text(x + w - 4, y, 3, "[↑]", (LIME, BLUE));
            g.hit(Area(x + 1, y, 3, 1), Menu(0));
            g.hit(Area(x + w - 4, y, 3, 1), Cmd("up"));
        }
        let sw = if w < 48 { 10 } else { 14 };
        let detail = if w >= 51 { 14 } else { 0 };
        let split = x + w - sw - 2;
        let sep = split - detail;
        let col = (GOLD, BLUE);
        g.center(x + 1, y + 1, sep - x - 1, "Name", col);
        if detail > 0 {
            g.center(sep + 1, y + 1, detail - 1, "Type", col);
        }
        g.center(split + 1, y + 1, sw, "Size", col);
        let max = h - 3;
        let selected = index(v, name);
        let first = selected.saturating_sub(max - 1);
        for k in 0..=max {
            let yy = y + 1 + k;
            for sx in [sep, split] {
                g.text(sx, yy, 1, "│", ink);
            }
            if k == 0 {
                continue;
            }
            let i = first + k - 1;
            let Some(row) = v.rows.get(i) else { continue };
            let active = selected == i && !passive;
            let bg = if active {
                if self.era == Era::Cow { GRAY } else { CYAN }
            } else {
                BLUE
            };
            let fg = if active {
                BLACK
            } else if row.folder {
                WHITE
            } else if dual {
                AQUA
            } else {
                GRAY
            };
            let pen = (fg, bg);
            if active {
                g.fill(Area(x + 1, yy, w - 2, 1), ' ', pen);
            }
            let filename = if row.folder {
                format!("\\{}", row.name)
            } else {
                format!(" {}", row.name)
            };
            g.text(x + 2, yy, sep - x - 3, &filename, pen);
            if detail > 0 {
                g.text(
                    sep + 2,
                    yy,
                    detail - 3,
                    if row.folder { "Directory" } else { "File" },
                    pen,
                );
            }
            let size = if row.folder {
                "<DIR>".into()
            } else {
                bytes(row.bytes)
            };
            g.text(split + 1, yy, sw, &format!("{size:>sw$}"), pen);
            g.hit(Area(x + 1, yy, w - 2, 1), Intent::Select(passive, i));
        }
        if v.rows.is_empty() {
            g.center(
                x + 1,
                y + 3,
                w - 2,
                if !v.disk.mounted {
                    "Drive offline"
                } else if !v.filter.is_empty() {
                    "No matches"
                } else {
                    "Empty directory"
                },
                ink,
            );
        }
        if !dual {
            g.fill(Area(x + w - 1, y + 1, 1, h - 2), '░', (GRAY, BLUE));
            for (row, sign, dir) in [(y + 1, "▲", -1), (y + h - 2, "▼", 1)] {
                g.text(x + w - 1, row, 1, sign, (BLACK, GRAY));
                g.hit(Area(x + w - 1, row, 1, 1), Intent::Move(dir));
            }
            let thumb = selected * (h - 5) / v.rows.len().saturating_sub(1).max(1);
            g.text(x + w - 1, y + 2 + thumb, 1, "█", ink);
        }
        let foot = if dual {
            format!(" {} items ", v.total)
        } else {
            format!(
                " {} of {} ",
                if v.rows.is_empty() {
                    0
                } else {
                    v.page * PAGE + selected + 1
                },
                v.total
            )
        };
        g.center(x + 2, y + h - 1, w - 4, &foot, ink);
        max
    }
    pub(super) fn draw_popup(&mut self, g: &mut Surface, v: &View) -> Option<Area> {
        let (w, h) = (g.w, g.h);
        if let Some(dialog) = &self.dialog {
            g.hits.clear();
            let width = (w - 8).min(82);
            let (title, text, edit, confirm) = match dialog {
                Dialog::Error(s) => ("File Manager", s.clone(), false, false),
                Dialog::Preview(name, s) => (name.as_str(), s.clone(), false, false),
                Dialog::Prompt(cmd, label, _) => {
                    let confirm =
                        matches!(cmd.op.as_str(), "trash" | "delete" | "to_copy" | "to_move");
                    (
                        label.as_str(),
                        if confirm {
                            format!("{}: {}?", label, cmd.name)
                        } else if cmd.op == "import_as" {
                            "Relative path (notes/today.txt). Public paths may be shared.".into()
                        } else if cmd.op == "search" {
                            "Name contains".into()
                        } else {
                            "Name".into()
                        },
                        !confirm,
                        true,
                    )
                }
            };
            let content = lines(&text, width - 6);
            let count = content.len().clamp(1, h - 9);
            let height = count + 6 + usize::from(edit) * 2;
            let (x, y) = ((w - width) / 2, (h - height) / 2);
            let area = Area(x, y, width, height);
            g.shadow(area);
            g.border(area, title, (BLACK, GRAY), true);
            self.dos.scroll = self.dos.scroll.min(content.len().saturating_sub(count));
            for (i, line) in content.iter().skip(self.dos.scroll).take(count).enumerate() {
                g.text(x + 3, y + 2 + i, width - 6, line, (BLACK, GRAY));
            }
            if content.len() > count {
                g.center(
                    x + 1,
                    y + height - 2,
                    width - 2,
                    "PgUp / PgDn",
                    (BLUE, GRAY),
                );
            }
            let field = Area(x + 3, y + 3, width - 6, 1);
            if edit {
                g.fill(field, ' ', (WHITE, BLUE));
            }
            let row = y + height - 3;
            if confirm {
                g.text(w / 2 - 14, row, 10, " [ OK ] ", (WHITE, BLUE));
                g.hit(Area(w / 2 - 14, row, 10, 1), Intent::Submit);
            }
            let start = if confirm { w / 2 + 3 } else { w / 2 - 5 };
            g.text(
                start,
                row,
                12,
                if confirm { " [Cancel] " } else { " [Close] " },
                (BLACK, CYAN),
            );
            g.hit(Area(start, row, 11, 1), Intent::Close);
            return edit.then_some(field);
        }
        if let Some((menu, sel)) = self.dos.menu {
            let items = self.entries(menu, v);
            let x = 1 + MENUS[..menu].iter().map(|s| s.len() + 2).sum::<usize>();
            let r = Area(x, 1, 25, items.len() + 2);
            g.hits.retain(|(area, _)| area.1 == 0);
            g.shadow(r);
            g.border(r, "", (BLACK, GRAY), false);
            for (i, (label, act)) in items.into_iter().enumerate() {
                let area = Area(x + 1, 2 + i, 23, 1);
                let current = match act {
                    Intent::Style(e) => self.era == e,
                    Intent::Size(m) => self.dos.mode == m,
                    _ => false,
                };
                let ink = if i == sel {
                    (WHITE, BLACK)
                } else {
                    (BLACK, GRAY)
                };
                g.fill(area, ' ', ink);
                let text = if menu == 4 {
                    format!("{label:<11} Ctrl+{}", i + 1)
                } else {
                    label.to_owned()
                };
                g.text(x + 3, 2 + i, 20, &text, ink);
                if current {
                    g.text(x + 1, 2 + i, 1, "√", ink);
                }
                g.hit(area, act);
            }
        }
        None
    }
}
fn drive_state(v: &View) -> &'static str {
    if !v.disk.mounted {
        "Offline"
    } else if v.disk.read_only {
        "Read only"
    } else {
        "Writable"
    }
}
