//! One bounded, mouse-addressable character display for the three DOS shells.
#[path = "dos/grid.rs"]
pub(super) mod grid;
#[path = "dos/layout.rs"]
mod layout;
#[cfg(test)]
#[path = "dos/tests.rs"]
mod tests;
use super::*;
use grid::{Area, Atlas, Grid, Mode};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Intent {
    Cmd(&'static str),
    Menu(usize),
    Style(Era),
    Size(Mode),
    Select(bool, usize),
    Move(isize),
    Pick(usize),
    Close,
    Submit,
    Scroll(isize),
    None,
}
type Surface = Grid<Intent>;
const MENUS: [&str; 6] = ["File", "Edit", "Drive", "View", "Style", "Grid"];
const HELP: &str = "Arrows and PgUp/PgDn move the cursor. Enter opens the selection.
Space shows the full name and path. Backspace goes up.
F10 or Alt + initial opens a menu. Esc closes it.
Click a label or use arrows and Enter.

File has import, export and trash. Edit has the device clipboard.
View has paging, search and refresh. Drive manages storage.

In Commander, Tab switches panes. Open a different directory in
the opposite pane before using F5 to copy or F6 to move.
Folders can only be moved. These commands replace the clipboard.
The inactive pane is a snapshot until activated.

Ctrl+1 through Ctrl+4 return to Windows styles.
Ctrl+5, 6, 7 switch DOS layouts. Grid controls the display size.";
pub(super) struct State {
    pub(super) mode: Mode,
    pub(super) atlas: Option<Atlas>,
    menu: Option<(usize, usize)>,
    other: Option<Arc<View>>,
    other_name: String,
    right: bool,
    scroll: usize,
}
impl Default for State {
    fn default() -> Self {
        let stored = std::env::var("SHOJI_GRID")
            .ok()
            .or_else(|| std::fs::read_to_string(Era::preference().with_file_name("grid.txt")).ok())
            .unwrap_or_default();
        let mode = Mode::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(stored.trim()))
            .unwrap_or(Mode::Standard);
        Self {
            mode,
            atlas: None,
            menu: None,
            other: None,
            other_name: String::new(),
            right: false,
            scroll: 0,
        }
    }
}
impl State {
    pub fn close_menu(&mut self) {
        self.menu = None;
        self.scroll = 0;
    }
    pub fn reset_panes(&mut self) {
        self.other = None;
        self.other_name.clear();
        self.right = false;
        self.close_menu();
    }
    pub fn receive(&mut self, name: &mut String, other: Arc<View>, swap: bool) {
        self.other = Some(other);
        if swap {
            self.right = !self.right;
            std::mem::swap(name, &mut self.other_name);
        }
    }
    pub(super) fn set_grid(&mut self, mode: Mode) {
        self.mode = mode;
        #[cfg(not(test))]
        {
            let file = Era::preference().with_file_name("grid.txt");
            let _ = std::fs::create_dir_all(file.parent().unwrap())
                .and_then(|_| std::fs::write(file, mode.name()));
        }
    }
}

fn index(view: &View, name: &str) -> usize {
    view.rows.iter().position(|r| r.name == name).unwrap_or(0)
}
fn lines(text: &str, width: usize) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let chars = line.replace('\t', "    ").chars().collect::<Vec<_>>();
        if chars.is_empty() {
            out.push(String::new());
        }
        out.extend(chars.chunks(width).map(|c| c.iter().collect::<String>()));
    }
    out
}

impl Desktop {
    fn dos_command(&mut self, op: &str, v: &View) {
        if self.busy {
            return;
        }
        self.dos.scroll = 0;
        let commander = self.era == Era::Commander;
        match op {
            "help" => {
                self.dialog = Some(Dialog::Preview(
                    "Shoji Help".into(),
                    if self.login.is_some() {
                        "Enter opens a document or directory. Space shows details.\nBackspace goes up. Tab switches Commander panes.\nF5 imports a new file. F6 exports. F8 deletes with confirmation.\nUse Drive to sign out. Ctrl+N opens File Manager.\nF10 opens menus. Ctrl+1 through Ctrl+7 change styles.".into()
                    } else {
                        HELP.into()
                    },
                ))
            }
            "details" => {
                let mut text = v.path.clone();
                if let Some(row) = v.rows.iter().find(|r| r.name == self.selected) {
                    let size = if row.folder {
                        "Directory".into()
                    } else {
                        format!("{} bytes", row.bytes)
                    };
                    text.push_str(&format!("\n\n{}\n{size}", row.name));
                }
                self.dialog = Some(Dialog::Preview("Details".into(), text));
            }
            "find" => {
                self.dialog = Some(Dialog::Prompt(
                    Command::new("search"),
                    "Filter by name (empty clears)".into(),
                    v.filter.clone(),
                ))
            }
            "clear" => self.act(Command::new("search")),
            "up" if v.breadcrumbs.len() > 1 => self.act(Command {
                size: (v.breadcrumbs.len() - 2) as u64,
                ..Command::new("ancestor")
            }),
            "up" if v.trash => self.act(Command::new("root")),
            "up" => {}
            "root" | "bin" | "refresh" | "next" | "prev" => self.act(Command::new(op)),
            "swap" if commander => {
                if let (Some(from), Some(to)) = (self.view.clone(), self.dos.other.clone()) {
                    self.send(Task::Visit {
                        from,
                        to,
                        transfer: None,
                    });
                }
            }
            "to_copy" | "to_move" if commander && self.login.is_none() => {
                let Some(dest) = self.dos.other.as_ref() else {
                    return;
                };
                let copy = op == "to_copy";
                if !v.disk.mounted
                    || v.disk.read_only
                    || v.trash
                    || dest.trash
                    || dest.breadcrumbs == v.breadcrumbs
                {
                    self.dialog = Some(Dialog::Error(
                        "Choose two different writable folders. Tab switches panes.".into(),
                    ));
                    return;
                }
                let Some(row) = v.rows.iter().find(|r| r.name == self.selected) else {
                    return;
                };
                if copy && row.folder {
                    self.dialog = Some(Dialog::Error(
                        "Only files can be copied. F6 can move a folder.".into(),
                    ));
                    return;
                }
                let label = if copy { "Copy" } else { "Move" };
                self.dialog = Some(Dialog::Prompt(
                    Command::item(op, &row.name),
                    format!("{label} to {}", dest.path),
                    String::new(),
                ));
            }
            _ => {
                if let Some(a) = v.actions.iter().find(|a| a.op == op) {
                    if self.enabled(v, a) {
                        self.run(a);
                    } else {
                        self.status = format!("{} unavailable for this selection", a.label);
                    }
                }
            }
        }
    }
    fn dos_ok(&mut self) {
        match self.dialog.take() {
            Some(Dialog::Prompt(cmd, _, _)) if matches!(cmd.op.as_str(), "to_copy" | "to_move") => {
                if let (Some(from), Some(to)) = (self.view.clone(), self.dos.other.clone()) {
                    let op = if cmd.op == "to_copy" { "copy" } else { "cut" };
                    self.send(Task::Visit {
                        from,
                        to,
                        transfer: Some(Command::item(op, &cmd.name)),
                    });
                }
            }
            Some(Dialog::Prompt(cmd, label, value)) => {
                if value.is_empty() && !matches!(cmd.op.as_str(), "search" | "trash" | "delete") {
                    self.dialog = Some(Dialog::Prompt(cmd, label, value));
                    return;
                }
                self.act(cmd.with(&value));
            }
            _ => {}
        }
        self.dos.scroll = 0;
    }
    fn dos_action(&mut self, ctx: &Context, v: &View, act: Intent, double: bool) {
        use Intent::*;
        if act != None && !matches!(act, Menu(_) | Pick(_)) {
            self.dos.menu = Option::None;
        }
        match act {
            None => {}
            Close => {
                self.dialog = Option::None;
                self.dos.close_menu();
            }
            Submit => self.dos_ok(),
            Style(era) => self.choose(ctx, era),
            Size(mode) => self.dos.set_grid(mode),
            Menu(m) => self.dos.menu = Some((m, 0)),
            Pick(i) => {
                if let Some((m, _)) = self.dos.menu {
                    self.dos.menu = Some((m, i));
                }
            }
            Scroll(n) => self.dos.scroll = self.dos.scroll.saturating_add_signed(n),
            Cmd("browser") => self.browser(ctx),
            Cmd("other") => self.open_other(ctx),
            Cmd("metrics") => self.open_metrics(ctx),
            Cmd(op) => self.dos_command(op, v),
            Move(delta) => {
                let i = index(v, &self.selected)
                    .saturating_add_signed(delta)
                    .min(v.rows.len().saturating_sub(1));
                if let Some(row) = v.rows.get(i) {
                    self.selected = row.name.clone();
                }
            }
            Select(passive, i) => {
                if passive {
                    if let Some(row) = self.dos.other.as_ref().and_then(|o| o.rows.get(i)) {
                        self.dos.other_name = row.name.clone();
                    }
                    self.dos_command("swap", v);
                } else if let Some(row) = v.rows.get(i) {
                    let same = self.selected == row.name;
                    self.selected = row.name.clone();
                    if same && double && !v.trash {
                        self.dos_command("open", v);
                    }
                }
            }
        }
        if act != None {
            ctx.request_repaint();
        }
    }

    fn dos_key(&self, key: Key, step: usize, v: &View) -> Intent {
        use Intent::*;
        if key == Key::Escape {
            return Close;
        }
        if self.dialog.is_some() {
            return match key {
                Key::Enter => Submit,
                Key::ArrowUp => Scroll(-1),
                Key::ArrowDown => Scroll(1),
                Key::PageUp => Scroll(-(step as isize)),
                Key::PageDown => Scroll(step as isize),
                _ => None,
            };
        }
        if let Some((m, i)) = self.dos.menu {
            let entries = self.entries(m, v);
            return match key {
                Key::ArrowLeft => Menu((m + MENUS.len() - 1) % MENUS.len()),
                Key::ArrowRight => Menu((m + 1) % MENUS.len()),
                Key::ArrowUp => Pick((i + entries.len() - 1) % entries.len()),
                Key::ArrowDown => Pick((i + 1) % entries.len()),
                Key::Enter => entries[i % entries.len()].1,
                Key::F10 => Close,
                _ => None,
            };
        }
        if let Some(i) = [
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
        ]
        .iter()
        .position(|k| *k == key)
        {
            return self.keys(v)[i].1;
        }
        match key {
            Key::Tab if self.era == Era::Commander => Cmd("swap"),
            Key::Enter if !v.trash => Cmd("open"),
            Key::Space => Cmd("details"),
            Key::Backspace => Cmd("up"),
            Key::ArrowUp => Move(-1),
            Key::ArrowDown => Move(1),
            Key::Home => Move(-(PAGE as isize)),
            Key::End => Move(PAGE as isize),
            Key::PageUp if index(v, &self.selected) == 0 && v.page > 0 => Cmd("prev"),
            Key::PageDown
                if index(v, &self.selected) + 1 == v.rows.len()
                    && (v.page + 1) * PAGE < v.total =>
            {
                Cmd("next")
            }
            Key::PageUp => Move(-(step as isize)),
            Key::PageDown => Move(step as isize),
            Key::Insert => Cmd("paste"),
            Key::Delete if !v.trash => self.keys(v)[7].1,
            _ => None,
        }
    }
    pub(super) fn dos_frame(&mut self, ctx: &Context) {
        let view = self.view.clone();
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let (w, h) = self.dos.mode.dimensions(r.size());
                let mut grid = Surface::new(w, h);
                let Some(v) = view else {
                    grid.center(
                        0,
                        h / 2,
                        w,
                        "Waiting for Chonkster...  Retrying automatically",
                        (15, 1),
                    );
                    grid.center(
                        1,
                        h / 2 + 2,
                        w - 2,
                        &format!("Port {}  {}", self.port, self.status),
                        (7, 1),
                    );
                    grid.paint(ui, &mut self.dos.atlas, r);
                    return;
                };
                if self.era == Era::Commander && self.dos.other.is_none() {
                    self.dos.other = Some(v.clone());
                }
                if !v.rows.iter().any(|row| row.name == self.selected) {
                    self.selected = v
                        .rows
                        .first()
                        .map(|row| row.name.clone())
                        .unwrap_or_default();
                }
                let step = self.draw_screen(&mut grid, &v);
                let edit = self.draw_popup(&mut grid, &v);
                grid.paint(ui, &mut self.dos.atlas, r);
                if let Some(Area(x, y, width, _)) = edit
                    && let Some(Dialog::Prompt(_, _, s)) = &mut self.dialog
                {
                    let cw = r.width() / w as f32;
                    let ch = r.height() / h as f32;
                    let rect = Rect::from_min_size(
                        r.min + vec2(x as f32 * cw, y as f32 * ch),
                        vec2(width as f32 * cw, ch),
                    );
                    ui.put(
                        rect,
                        TextEdit::singleline(s)
                            .frame(false)
                            .margin(0.)
                            .font(FontId::monospace(ch * 0.79))
                            .text_color(Color32::WHITE)
                            .desired_width(rect.width()),
                    )
                    .request_focus();
                }
                let (pos, click, double, wheel, key) = ctx.input(|i| {
                    (
                        i.pointer.hover_pos(),
                        i.pointer.primary_clicked(),
                        i.pointer.button_double_clicked(PointerButton::Primary),
                        i.raw_scroll_delta.y,
                        i.events.iter().find_map(|e| {
                            if let Event::Key {
                                key,
                                pressed: true,
                                modifiers,
                                ..
                            } = e
                                && !modifiers.ctrl
                                && !modifiers.alt
                                && !modifiers.command
                            {
                                Some(*key)
                            } else {
                                None
                            }
                        }),
                    )
                });
                let hit = pos
                    .filter(|p| r.contains(*p))
                    .and_then(|p| {
                        grid.at(
                            ((p.x - r.left()) * w as f32 / r.width()) as usize,
                            ((p.y - r.top()) * h as f32 / r.height()) as usize,
                        )
                    })
                    .copied();
                if hit.is_some() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let mnemonic = if self.dialog.is_none() {
                    ctx.input_mut(|i| {
                        [Key::F, Key::E, Key::D, Key::V, Key::S, Key::G]
                            .into_iter()
                            .position(|key| i.consume_key(Modifiers::ALT, key))
                    })
                } else {
                    None
                };
                let action = if let Some(menu) = mnemonic {
                    Intent::Menu(menu)
                } else if click {
                    hit.unwrap_or(if self.dos.menu.is_some() {
                        Intent::Close
                    } else {
                        Intent::None
                    })
                } else if wheel != 0. && self.dos.menu.is_none() {
                    let delta = if wheel < 0. { 3 } else { -3 };
                    if self.dialog.is_some() {
                        Intent::Scroll(delta)
                    } else {
                        Intent::Move(delta)
                    }
                } else if let Some(k) = key {
                    self.dos_key(k, step, &v)
                } else {
                    Intent::None
                };
                if !self.busy
                    || matches!(
                        action,
                        Intent::Style(_)
                            | Intent::Menu(_)
                            | Intent::Pick(_)
                            | Intent::Close
                            | Intent::Size(_)
                    )
                {
                    self.dos_action(ctx, &v, action, double);
                }
                if self.dialog.is_none() && !self.busy {
                    if v.disk.scanning {
                        ctx.request_repaint_after(Duration::from_millis(500));
                        if self.next_scan <= Instant::now() {
                            self.act(Command::new("refresh"));
                            self.next_scan = Instant::now() + Duration::from_millis(500);
                        }
                    }
                    if !v.trash
                        && !v.disk.read_only
                        && v.disk.mounted
                        && let Some(path) =
                            ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
                    {
                        self.import(path);
                    }
                }
            });
    }
}
