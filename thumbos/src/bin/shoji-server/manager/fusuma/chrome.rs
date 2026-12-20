use super::*;

pub(super) const ITEMS: [(&str, &str); 9] = [
    ("Program Manager", MANAGER),
    ("File Manager", "--chonkster"),
    ("Documents", "--storage"),
    ("HouseMetrics", "--metrics"),
    ("SRE Monitor", "--sre"),
    ("TownSquare", "--town"),
    ("Bot Manager", "--bots"),
    ("Post Office", "--mail"),
    ("Party", "--party"),
];
pub(super) const SHORTCUTS: [(&str, &str); 8] = [
    ("Programs", MANAGER),
    ("File Manager", "--chonkster"),
    ("Documents", "--storage"),
    ("HouseMetrics", "--metrics"),
    ("Notepad", "--notepad"),
    ("Transfers", "--transfers"),
    ("Command", "--shell"),
    ("Settings", "--settings"),
];
pub(super) fn name(era: Era) -> &'static str {
    match era {
        Era::W1 => "Windows 1",
        Era::W2 => "Windows 2",
        Era::W311 => "Windows 3.11",
        Era::W95 => "Windows 95",
        Era::Cow => "COW",
        Era::Turbo => "Turbo Vision",
        Era::Commander => "Commander",
    }
}
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
const BLUE: Color32 = rgb(0, 0, 168);
const CYAN: Color32 = rgb(85, 255, 255);
const GOLD: Color32 = rgb(255, 255, 85);
const GRAY: Color32 = rgb(192, 192, 192);
#[derive(Clone, Copy)]
pub(super) struct Skin {
    pub era: Era,
    pub wall: Color32,
    pub face: Color32,
    pub accent: Color32,
    pub ink: Color32,
    pub bar: Color32,
}
impl Skin {
    pub fn new(era: Era) -> Self {
        let (wall, face, accent, ink, bar) = match era {
            Era::W1 => (BLACK, WHITE, BLUE, WHITE, GOLD),
            Era::W2 => (rgb(136, 136, 136), WHITE, BLUE, WHITE, CYAN),
            Era::W311 => (rgb(0, 128, 128), GRAY, rgb(0, 0, 128), WHITE, GRAY),
            Era::W95 => (rgb(0, 128, 128), GRAY, rgb(0, 0, 128), WHITE, GRAY),
            Era::Cow => (BLUE, GRAY, BLACK, WHITE, WHITE),
            Era::Turbo => (rgb(0, 0, 126), GRAY, rgb(0, 156, 156), BLACK, GRAY),
            Era::Commander => (rgb(0, 0, 115), CYAN, rgb(0, 170, 170), BLACK, CYAN),
        };
        Self {
            era,
            wall,
            face,
            accent,
            ink,
            bar,
        }
    }
    pub fn font(&self, n: f32) -> FontId {
        if self.era.dos() {
            FontId::monospace(n)
        } else {
            FontId::proportional(n)
        }
    }
    fn raised(&self) -> bool {
        matches!(self.era, Era::W95 | Era::W311)
    }
    fn box_at(&self, p: &Painter, r: Rect, color: Color32, down: bool) {
        p.rect_filled(r, 0., color);
        if self.raised() {
            bevel(p, r, down);
        } else {
            outline(p, r, BLACK);
        }
    }
    pub fn background(&self, p: &Painter, r: Rect) {
        p.rect_filled(r, 0., self.wall);
        if matches!(self.era, Era::Turbo | Era::W2) {
            let mut mesh = Mesh::default();
            for row in 0..(r.height() / 5.) as i32 {
                for col in 0..(r.width() / 6.) as i32 {
                    mesh.add_colored_rect(
                        Rect::from_min_size(
                            r.min + vec2((6 * col + row % 2 * 3) as f32, (5 * row) as f32),
                            Vec2::splat(1.),
                        ),
                        Color32::from_white_alpha(96),
                    );
                }
            }
            p.add(mesh);
        }
    }
    pub fn window(&self, p: &Painter, w: &Pane, active: bool, hover: Option<Pos2>) {
        let r = w.rect;
        let cap = w.cap();
        if self.era != Era::W1 && !w.place.zoom {
            p.rect_filled(
                r.translate(vec2(5., 5.)),
                0.,
                Color32::from_black_alpha(130),
            );
        }
        self.box_at(p, r, self.face, false);
        if self.era.dos() {
            outline(p, r, if active { CYAN } else { GRAY });
            if self.era != Era::Cow {
                outline(p, r.shrink(2.), self.wall);
            }
        }
        let fill = if active {
            self.accent
        } else if self.era.dos() {
            BLUE
        } else {
            rgb(107, 113, 118)
        };
        let ink = if active { self.ink } else { WHITE };
        p.rect_filled(cap, 0., fill);
        let left = cap.left_center() + vec2(6., -9.);
        if self.era.dos() {
            p.text(left, Align2::LEFT_TOP, "[■]", self.font(15.), ink);
        } else if self.era == Era::W95 {
            symbol(p, left, &w.flag, 0.80);
        } else {
            let b = Rect::from_min_size(cap.min, vec2(27., CAP - 1.));
            self.box_at(p, b, self.face, false);
            p.rect_filled(Rect::from_center_size(b.center(), vec2(13., 3.)), 0., BLACK);
        }
        let title = cap
            .with_min_x(cap.left() + 34.)
            .with_max_x(cap.right() - 88.);
        let (pt, anchor) = if self.era == Era::W95 {
            (title.left_center(), Align2::LEFT_CENTER)
        } else {
            (title.center(), Align2::CENTER_CENTER)
        };
        p.with_clip_rect(title)
            .text(pt, anchor, &w.title, self.font(16.), ink);
        for (i, b) in controls(cap).into_iter().enumerate() {
            let hot = hover.is_some_and(|pt| b.contains(pt));
            if self.era.dos() {
                p.text(
                    b.center(),
                    Align2::CENTER_CENTER,
                    ["[-]", "[+]", "[x]"][i],
                    self.font(14.),
                    if hot { GOLD } else { ink },
                );
                continue;
            }
            self.box_at(p, b, if hot { WHITE } else { self.face }, false);
            let c = b.center();
            let line = |a: Vec2, z: Vec2| {
                p.line_segment([c + a, c + z], Stroke::new(2_f32, BLACK));
            };
            match i {
                0 => line(vec2(-5., 4.), vec2(4., 4.)),
                1 => {
                    let rr = Rect::from_center_size(c, vec2(11., 10.));
                    if w.place.zoom {
                        outline(p, rr.translate(vec2(2., -2.)), BLACK);
                    }
                    outline(p, rr, BLACK);
                    line(vec2(-5., -4.), vec2(5., -4.));
                }
                _ => {
                    line(vec2(-5., -5.), vec2(5., 5.));
                    line(vec2(-5., 5.), vec2(5., -5.));
                }
            }
        }
    }
    pub fn shortcuts(&self, p: &Painter, desk: &Desk, point: Option<Pos2>) {
        for (i, (label, flag)) in SHORTCUTS.iter().enumerate() {
            let r = shortcut_rect(desk.work, i);
            if point.is_some_and(|at| r.contains(at)) {
                p.rect_filled(r, 0., Color32::from_white_alpha(30));
            }
            symbol(p, pos2(r.center().x - 18., r.top() + 4.), flag, 1.7);
            let at = pos2(r.center().x, r.bottom() - 15.);
            p.text(
                at + vec2(1., 1.),
                Align2::CENTER_CENTER,
                label,
                self.font(14.),
                BLACK,
            );
            p.text(at, Align2::CENTER_CENTER, label, self.font(14.), WHITE);
        }
    }
}
fn outline(p: &Painter, r: Rect, c: Color32) {
    p.rect_stroke(r, 0., Stroke::new(1_f32, c), StrokeKind::Inside);
}
pub(super) fn controls(r: Rect) -> [Rect; 3] {
    [0, 1, 2].map(|i| {
        Rect::from_min_size(
            r.right_top() + vec2(-78. + 25. * i as f32, 3.),
            vec2(23., 22.),
        )
    })
}
pub(super) fn shortcut_rect(r: Rect, i: usize) -> Rect {
    let count = ((r.height() - 9.) / 77.).floor().max(1.) as usize;
    Rect::from_min_size(
        r.min
            + vec2(
                6. + (i / count) as f32 * 109.,
                8. + (i % count) as f32 * 77.,
            ),
        vec2(106., 72.),
    )
}
// Pixel art shared by shortcuts, title bars and the program menu.
fn symbol(p: &Painter, at: Pos2, flag: &str, scale: f32) {
    let q = |x: i32, y: i32, w: i32, h: i32, c: Color32| {
        let pos = at + vec2(x as f32, y as f32) * scale;
        p.rect_filled(
            Rect::from_min_size(pos, vec2(w as f32, h as f32) * scale),
            0.,
            c,
        );
    };
    let gold = rgb(255, 200, 28);
    match flag {
        "--chonkster" | "--storage" | "--cleanup" | "--inspector" => {
            q(0, 3, 10, 5, BLACK);
            q(0, 6, 22, 14, BLACK);
            q(1, 4, 8, 4, GOLD);
            q(1, 7, 20, 12, gold);
            q(1, 7, 20, 2, WHITE);
            if flag != "--storage" {
                q(10, 9, 11, 9, NAVY);
                q(11, 10, 9, 3, GRAY);
                q(12, 15, 7, 3, WHITE);
            }
        }
        "--party" => {
            q(1, 2, 20, 19, BLACK);
            q(2, 3, 18, 17, WHITE);
            q(2, 3, 18, 4, rgb(190, 27, 53));
            for x in [5, 15] {
                q(x, 0, 2, 5, BLACK);
            }
            for y in [9, 13, 17] {
                for x in [4, 8, 12, 16] {
                    q(x, y, 2, 2, NAVY);
                }
            }
            q(11, 12, 4, 4, rgb(201, 24, 46));
        }
        "--mail" => {
            q(0, 4, 22, 15, BLACK);
            q(1, 5, 20, 13, WHITE);
            for i in 0..10 {
                for x in [1 + i, 20 - i] {
                    q(x, 5 + i * 2 / 3, 1, 2, NAVY);
                    if i < 7 {
                        q(x, 17 - i, 1, 1, GRAY);
                    }
                }
            }
            q(9, 11, 4, 3, rgb(201, 38, 48));
        }
        "--bots" => {
            q(10, 1, 2, 6, BLACK);
            q(9, 0, 4, 3, rgb(188, 38, 45));
            q(0, 9, 22, 6, BLACK);
            q(2, 5, 18, 14, BLACK);
            q(3, 6, 16, 12, GRAY);
            q(3, 6, 16, 1, WHITE);
            q(5, 8, 12, 5, NAVY);
            for x in [7, 13] {
                q(x, 9, 2, 3, CYAN);
            }
            for x in [7, 10, 13] {
                q(x, 15, 2, 1, BLACK);
            }
        }
        "--town" => {
            for (x, y, color) in [(0, 1, WHITE), (7, 9, CYAN)] {
                q(x, y, 15, 10, BLACK);
                q(x + 1, y + 1, 13, 8, color);
                for i in 0..3 {
                    q(x + 2, y + 10 + i, 3 - i, 1, BLACK);
                    q(x + 3 + i * 4, y + 4, 2, 2, NAVY);
                }
            }
        }
        "--clock" | "--timer" => {
            if flag == "--timer" {
                q(7, 0, 8, 3, BLACK);
                q(8, 0, 6, 2, gold);
            }
            for i in 0..17 {
                let trim = [5, 3, 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 3, 5][i];
                q(2 + trim, 3 + i as i32, 18 - 2 * trim, 1, NAVY);
                if i > 0 && i < 16 {
                    q(3 + trim, 3 + i as i32, 16 - 2 * trim, 1, WHITE);
                }
            }
            q(10, 5, 2, 8, BLACK);
            q(10, 11, 6, 2, BLACK);
            q(10, 11, 2, 2, rgb(190, 30, 40));
        }
        "--map" | "--album" => {
            q(0, 2, 22, 17, BLACK);
            q(1, 3, 20, 15, WHITE);
            if flag == "--album" {
                q(2, 4, 18, 12, CYAN);
                q(14, 5, 4, 4, gold);
                for i in 0..8 {
                    q(9 - i, 9 + i, 2 + i * 2, 1, TEAL);
                }
            } else {
                q(2, 4, 8, 12, TEAL);
                q(11, 4, 9, 5, NAVY);
                q(11, 10, 5, 6, gold);
                q(17, 10, 3, 6, BLUE);
            }
        }
        "--find" | "--doctor" => {
            q(2, 2, 13, 13, BLACK);
            q(3, 3, 11, 11, CYAN);
            q(4, 4, 9, 9, WHITE);
            for i in 0..7 {
                q(12 + i, 12 + i, 4, 4, BLACK);
                q(13 + i, 13 + i, 2, 2, TEAL);
            }
            if flag == "--doctor" {
                let c = rgb(193, 19, 49);
                q(5, 7, 7, 3, c);
                q(7, 5, 3, 7, c);
            }
        }
        "--signal" => {
            for i in 0..4 {
                q(1 + i * 5, 15 - i * 4, 4, 5 + i * 4, BLACK);
                q(2 + i * 5, 16 - i * 4, 2, 3 + i * 4, rgb(21, 177, 65));
            }
        }
        "--power" => {
            q(0, 6, 20, 11, BLACK);
            q(20, 9, 2, 5, BLACK);
            q(1, 7, 18, 9, WHITE);
            for x in [2, 6, 10] {
                q(x, 8, 3, 7, TEAL);
            }
        }
        "--neighborhood" => {
            q(10, 6, 2, 7, NAVY);
            q(4, 11, 14, 3, NAVY);
            for (x, y) in [(6, 0), (0, 13), (12, 13)] {
                q(x, y, 10, 8, BLACK);
                q(x + 1, y + 1, 8, 6, GRAY);
                q(x + 2, y + 2, 6, 4, TEAL);
            }
        }
        "--transfers" => {
            for i in 0..2 {
                let y = i * 10;
                let c = if i == 0 { GOLD } else { CYAN };
                q(2, y + 3, 18, 5, BLACK);
                q(3, y + 4, 16, 3, c);
                for j in 0..5 {
                    let x = if i == 0 { 15 + j } else { 6 - j };
                    q(x, y + j, 1, 11 - j * 2, BLACK);
                    q(x, y + j + 1, 1, 9 - j * 2, c);
                }
            }
        }
        "--notepad" | "--devices" => {
            q(3, 1, 16, 20, BLACK);
            q(4, 2, 14, 18, WHITE);
            q(4, 2, 14, 3, CYAN);
            for y in [7, 10, 13, 16] {
                q(6, y, 10, 1, BLUE);
            }
            for i in 0..12 {
                q(19 - i, 7 + i, 3, 3, BLACK);
                q(19 - i, 7 + i, 2, 2, gold);
            }
        }
        "--settings" => {
            for (i, x) in [2, 9, 16].iter().enumerate() {
                q(*x, 1, 4, 20, BLACK);
                q(*x + 1, 2, 2, 18, GRAY);
                let y = [5, 13, 8][i];
                q(*x - 1, y, 7, 6, BLACK);
                q(*x, y + 1, 5, 4, WHITE);
                q(*x, y + 2, 5, 2, CYAN);
            }
        }
        _ => {
            q(0, 1, 22, 17, BLACK);
            q(1, 2, 20, 15, GRAY);
            q(2, 3, 18, 13, if flag == MANAGER { WHITE } else { NAVY });
            q(7, 18, 8, 2, GRAY);
            q(4, 20, 14, 1, BLACK);
            q(4, 19, 14, 1, WHITE);
            match flag {
                MANAGER => {
                    q(2, 3, 18, 3, BLUE);
                    for i in 0..3 {
                        q(3 + i * 6, 8, 4, 5, [gold, TEAL, BLUE][i as usize]);
                        q(3 + i * 6, 14, 4, 1, BLACK);
                    }
                }
                "--shell" => {
                    for j in 0..4 {
                        q(4 + j, 6 + j, 1, 1, WHITE);
                        q(4 + j, 12 - j, 1, 1, WHITE);
                    }
                    q(10, 12, 6, 1, WHITE);
                }
                _ => {
                    for i in 0..15 {
                        q(
                            4 + i,
                            [10, 10, 9, 7, 4, 7, 11, 13, 10, 9, 8, 5, 9, 11, 10][i as usize],
                            1,
                            2,
                            CYAN,
                        );
                    }
                }
            }
        }
    }
}

pub(super) struct Item {
    pub rect: Rect,
    pub action: Action,
    label: String,
    icon: Option<String>,
    pub down: bool,
}
impl Desk {
    fn early_icons(&self) -> bool {
        matches!(self.era, Era::W1 | Era::W2 | Era::W311)
            && self.windows.iter().any(|p| p.place.minimized)
    }
    pub(super) fn bar_height(&self) -> f32 {
        if self.era.dos() {
            BAR + 24.
        } else if self.early_icons() {
            64.
        } else {
            BAR
        }
    }
    pub(super) fn bar(&self) -> Vec<Item> {
        let mut items = Vec::new();
        let r = Rect::from_min_size(
            self.work.left_bottom(),
            vec2(self.work.width(), self.bar_height()),
        );
        let first = if self.era == Era::W95 {
            "Start"
        } else if self.era.dos() {
            "F10 Menu"
        } else {
            "Programs"
        };
        items.push(Item {
            rect: Rect::from_min_size(r.min + vec2(4., 4.), vec2(105., 31.)),
            action: Action::Menu,
            label: first.into(),
            icon: Some(MANAGER.into()),
            down: self.menu == Some(Menu::Start),
        });
        let early = self.early_icons();
        let tasks = self
            .tasks
            .iter()
            .filter_map(|k| self.index(k))
            .map(|i| &self.windows[i])
            .filter(|p| !early || p.place.minimized)
            .collect::<Vec<_>>();
        let w =
            ((r.width() - 267.) / tasks.len().max(1) as f32).min(if early { 125. } else { 181. });
        for (i, p) in tasks.into_iter().enumerate() {
            let active = self.active.as_deref() == Some(p.id());
            items.push(Item {
                rect: Rect::from_min_size(
                    r.min + vec2(115. + i as f32 * w, 4.),
                    vec2((w - 3.).max(2.), if early { 55. } else { 31. }),
                ),
                action: if active {
                    Action::Minimize(p.id().into())
                } else {
                    Action::Focus(p.id().into())
                },
                label: p.title.clone(),
                icon: Some(p.flag.clone()),
                down: active,
            });
        }
        items.push(Item {
            rect: Rect::from_min_size(r.right_top() + vec2(-146., 4.), vec2(142., 31.)),
            action: Action::Styles,
            label: if self.era.dos() {
                format!("F9 {}", name(self.era))
            } else {
                format!("{}  ...", name(self.era))
            },
            icon: None,
            down: self.menu == Some(Menu::Styles),
        });
        if self.era.dos() {
            let keys = [
                ("^F3 Desktop", Action::ShowDesktop),
                ("^F5 Tile", Action::Tile),
                ("^F6 Cascade", Action::Cascade),
                ("F9 Style", Action::Styles),
                ("F10 Menu", Action::Menu),
                ("F11 Full", Action::Fullscreen),
            ];
            let width = (r.width() - 8.) / keys.len() as f32;
            for (i, (label, action)) in keys.into_iter().enumerate() {
                items.push(Item {
                    rect: Rect::from_min_size(
                        r.min + vec2(4. + i as f32 * width, 37.),
                        vec2(width - 1., 23.),
                    ),
                    action,
                    label: label.into(),
                    icon: None,
                    down: false,
                });
            }
        }
        items
    }
    pub(super) fn popup(&self) -> Vec<Item> {
        let mut list = Vec::new();
        let mut row = |rect: Rect, label: &str, icon: Option<&str>, action: Action, down| {
            list.push(Item {
                rect,
                label: label.into(),
                icon: icon.map(str::to_owned),
                action,
                down,
            })
        };
        match self.menu {
            Some(Menu::Styles) => {
                for (i, era) in Era::ALL.into_iter().enumerate() {
                    let r = Rect::from_min_size(
                        self.work.right_bottom() + vec2(-226., -242. + i as f32 * 34.),
                        vec2(222., 34.),
                    );
                    row(
                        r,
                        &format!(" Ctrl+{}     {}", i + 1, name(era)),
                        None,
                        Action::Style(era),
                        self.era == era,
                    );
                }
            }
            Some(Menu::Start) => {
                let mut left = ITEMS
                    .iter()
                    .map(|(t, f)| (*t, Some(*f), Action::Open((*f).into())))
                    .collect::<Vec<_>>();
                left.extend([
                    ("Tile windows", None, Action::Tile),
                    ("Cascade windows", None, Action::Cascade),
                    ("Show desktop", None, Action::ShowDesktop),
                    ("Desktop style…", None, Action::Styles),
                    ("Full screen    F11", None, Action::Fullscreen),
                ]);
                let right = Manager::catalog()
                    .map(|(t, f)| (t, Some(f), Action::Open(f.into())))
                    .collect::<Vec<_>>();
                let n = left.len().max(right.len()) as f32;
                let h = ((self.work.height() - 12.) / n).min(35.);
                let top = self.work.bottom() - h * n - 4.;
                for (col, apps) in [left, right].into_iter().enumerate() {
                    for (i, (title, flag, act)) in apps.into_iter().enumerate() {
                        let r = Rect::from_min_size(
                            pos2(
                                self.work.left() + 5. + col as f32 * 219.,
                                top + i as f32 * h,
                            ),
                            vec2(219., h),
                        );
                        row(r, title, flag, act, false);
                    }
                }
            }
            None => {}
        }
        list
    }
    pub(super) fn paint_bar(&self, p: &Painter, skin: Skin, pt: Option<Pos2>) {
        let r = Rect::from_min_size(
            self.work.left_bottom(),
            vec2(self.work.width(), self.bar_height()),
        );
        skin.box_at(p, r, skin.bar, false);
        for menu in [false, true] {
            let items = if menu { self.popup() } else { self.bar() };
            if menu && !items.is_empty() {
                let r = items
                    .iter()
                    .fold(Rect::NOTHING, |r, i| r.union(i.rect))
                    .expand(3.);
                skin.box_at(p, r, skin.face, false);
            }
            for (index, item) in items.into_iter().enumerate() {
                let rect = item.rect;
                let hover = pt.is_some_and(|pt| rect.contains(pt));
                let on = menu && self.selection.map_or(hover || item.down, |i| i == index);
                if !menu
                    && rect.height() > 40.
                    && let Some(flag) = &item.icon
                {
                    if hover {
                        p.rect_filled(rect, 0., WHITE);
                    }
                    let paint = p.with_clip_rect(rect);
                    symbol(&paint, rect.center_top() + vec2(-16., 1.), flag, 1.50);
                    paint.text(
                        rect.center_bottom() - vec2(0., 10.),
                        Align2::CENTER_CENTER,
                        &item.label,
                        skin.font(13.),
                        BLACK,
                    );
                    continue;
                }
                if !menu && rect.height() < 25. {
                    p.rect_filled(rect, 0., if hover { BLACK } else { BLUE });
                    p.with_clip_rect(rect).text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        &item.label,
                        skin.font(14.),
                        if hover { GOLD } else { WHITE },
                    );
                    continue;
                }
                if menu {
                    p.rect_filled(rect, 0., if on { skin.accent } else { skin.face });
                    if item.icon.is_none() && item.label == "Tile windows" {
                        p.hline(rect.x_range(), rect.top(), Stroke::new(1_f32, BLACK));
                    }
                } else {
                    skin.box_at(
                        p,
                        rect,
                        if hover {
                            WHITE
                        } else if item.down {
                            rgb(230, 230, 230)
                        } else {
                            skin.bar
                        },
                        item.down,
                    );
                }
                let paint = p.with_clip_rect(rect.shrink(2.));
                let mut at = rect.left_center() + vec2(8., 0.);
                if let Some(flag) = item.icon {
                    symbol(&paint, at - vec2(2., 10.), &flag, 0.95);
                    at.x += 26.;
                }
                paint.text(
                    at,
                    Align2::LEFT_CENTER,
                    item.label,
                    skin.font(14.),
                    if on { skin.ink } else { BLACK },
                );
            }
        }
    }
}
