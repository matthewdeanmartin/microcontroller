//! Shoji's display styles. The wire session, selection and pending transfers
//! belong to Desktop, so switching an era never recreates the device view.
use super::*;
use std::path::PathBuf;

const BLUE: Color32 = Color32::from_rgb(85, 85, 255);
const INK: Color32 = Color32::BLACK;
const DEEP: Color32 = Color32::from_rgb(0, 0, 128);
const GRAY: Color32 = Color32::from_gray(192);
const EDGE: Stroke = Stroke {
    width: 1.,
    color: INK,
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum Era {
    W1,
    W2,
    W311,
    W95,
    Cow,
    Turbo,
    Commander,
}
impl Era {
    pub(super) const ALL: [Self; 7] = [
        Self::W1,
        Self::W2,
        Self::W311,
        Self::W95,
        Self::Cow,
        Self::Turbo,
        Self::Commander,
    ];
    pub(super) fn dos(self) -> bool {
        matches!(self, Self::Cow | Self::Turbo | Self::Commander)
    }
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::W1 => "1",
            Self::W2 => "2",
            Self::W311 => "3.11",
            Self::W95 => "95",
            Self::Cow => "COW",
            Self::Turbo => "Turbo",
            Self::Commander => "Commander",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|era| era.id().eq_ignore_ascii_case(s.trim()))
    }
    pub(super) fn preference() -> PathBuf {
        manager::home().join("shoji-style.txt")
    }
    pub fn load() -> Self {
        std::env::var("SHOJI_THEME")
            .ok()
            .and_then(|s| Self::parse(&s))
            .or_else(|| {
                std::fs::read_to_string(Self::preference())
                    .ok()
                    .and_then(|s| Self::parse(&s))
            })
            .unwrap_or(Self::W95)
    }
    fn early(self) -> bool {
        matches!(self, Self::W1 | Self::W2)
    }
    pub fn face(self) -> Color32 {
        match self {
            Self::W95 => SILVER,
            Self::W311 => GRAY,
            _ => WHITE,
        }
    }
    pub fn wall(self) -> Color32 {
        match self {
            Self::W1 => INK,
            Self::W2 => Color32::from_gray(164),
            Self::W311 => Color32::from_rgb(0, 128, 128),
            Self::W95 => TEAL,
            _ => INK,
        }
    }
    pub fn margin(self) -> i8 {
        match self {
            Self::W1 => 2,
            Self::W2 => 27,
            _ => 18,
        }
    }
    fn menu(self) -> Color32 {
        match self {
            Self::W1 => Color32::from_rgb(255, 255, 85),
            Self::W2 => Color32::from_rgb(85, 255, 255),
            _ => WHITE,
        }
    }
    fn font(self) -> FontId {
        if self.early() {
            FontId::monospace(16.)
        } else {
            FontId::proportional(15.)
        }
    }
    pub fn apply(self, ctx: &Context) {
        setup(ctx);
        if self == Self::W95 {
            return;
        }
        ctx.style_mut(|s| {
            s.visuals.window_fill = self.face();
            s.visuals.selection.bg_fill = if self.early() { INK } else { DEEP };
            s.visuals.override_text_color = Some(INK);
            s.visuals.window_stroke = EDGE;
            s.visuals.widgets.inactive.bg_stroke = EDGE;
            s.visuals.widgets.inactive.weak_bg_fill = self.face();
            for id in [TextStyle::Body, TextStyle::Button] {
                s.text_styles.insert(id, self.font());
            }
        });
    }
    pub fn control(self, ui: &mut Ui, label: &str, enabled: bool) -> Response {
        if !self.early() {
            return button(ui, label, enabled);
        }
        ui.add_enabled(enabled, Button::new(label).fill(WHITE).stroke(EDGE))
    }
}

fn paint(p: &Painter, r: Rect, color: Color32) {
    p.rect_filled(r, 0., color);
    p.rect_stroke(r, 0., EDGE, StrokeKind::Inside);
}
fn band(ui: &mut Ui, r: Rect, content: impl FnOnce(&mut Ui)) {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.shrink_clip_rect(r);
            content(ui);
        },
    );
}
fn stipple(p: &Painter, r: Rect) {
    let mut mesh = Mesh::default();
    for i in 0..4 {
        let dy = i as f32;
        for j in (i % 2..r.width() as usize).step_by(2) {
            for y in [r.top() + dy, r.bottom() - dy - 1.] {
                mesh.add_colored_rect(
                    Rect::from_min_size(pos2(r.left() + j as f32, y), Vec2::splat(1.)),
                    INK,
                );
            }
        }
        for j in (i % 2..r.height() as usize).step_by(2) {
            for x in [r.left() + dy, r.right() - dy - 1.] {
                mesh.add_colored_rect(
                    Rect::from_min_size(pos2(x, r.top() + j as f32), Vec2::splat(1.)),
                    INK,
                );
            }
        }
    }
    p.add(mesh);
}

impl Desktop {
    pub(super) fn choose(&mut self, ctx: &Context, era: Era) {
        if era == self.era {
            return;
        }
        self.era = era;
        self.dos.close_menu();
        self.minimized = false;
        era.apply(ctx);
        if fusuma::change_era(ctx, era) {
            return;
        }
        #[cfg(not(test))]
        {
            let file = Era::preference();
            if std::fs::create_dir_all(file.parent().unwrap())
                .and_then(|_| std::fs::write(file, era.id()))
                .is_err()
            {
                self.status = "Style changed for this session only".into();
            }
        }
        ctx.request_repaint();
    }
    pub(super) fn switch_style(&mut self, ctx: &Context) {
        for (key, era) in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
        ]
        .into_iter()
        .zip(Era::ALL)
        {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key)) {
                self.choose(ctx, era);
            }
        }
    }
    pub(super) fn picker(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label("Style");
        for (index, era) in Era::ALL.into_iter().take(4).enumerate() {
            let active = self.era == era;
            let res = ui.add(
                Button::new(RichText::new(era.id()).color(if active { WHITE } else { INK }))
                    .min_size(vec2(39., 24.))
                    .fill(if active {
                        if era.early() { INK } else { DEEP }
                    } else {
                        self.era.face()
                    })
                    .stroke(EDGE),
            );
            if res
                .on_hover_text(format!("Windows {}   •   Ctrl+{}", era.id(), index + 1))
                .clicked()
            {
                self.choose(ui.ctx(), era);
            }
        }
        ui.menu_button("DOS ▾", |ui| {
            for (i, era) in Era::ALL.into_iter().enumerate().skip(4) {
                if ui
                    .button(format!("{}    Ctrl+{}", era.id(), i + 1))
                    .clicked()
                {
                    ui.close();
                    self.choose(ui.ctx(), era);
                }
            }
        });
    }
    fn caption(&mut self, ui: &mut Ui, r: Rect, title: &str, child: bool) {
        let early = self.era.early();
        let p = ui.painter().clone();
        paint(&p, r, if early { BLUE } else { DEEP });
        let center = r.center();
        let sz = r.height();
        let left = Rect::from_min_size(r.min, Vec2::splat(sz));
        paint(&p, left, self.era.face());
        if !early {
            bevel(&p, left.shrink(1.), false);
        }
        for offset in if self.era == Era::W1 {
            &[-5., 0., 5.][..]
        } else {
            &[0.]
        } {
            let mid = left.center() + vec2(0., *offset);
            p.line_segment(
                [mid - vec2(7., 0.), mid + vec2(7., 0.)],
                Stroke::new(2.0_f32, INK),
            );
        }
        if ui
            .interact(left, ui.id().with(("system", child)), Sense::click())
            .on_hover_text("Minimize")
            .clicked()
        {
            self.minimized = true;
        }
        let clip = r.shrink2(vec2(sz * 2. + 5., 1.));
        let caption = p.with_clip_rect(clip);
        let galley = caption.layout_no_wrap(title.to_owned(), self.era.font(), WHITE);
        let at = pos2(
            (center.x - galley.size().x / 2.).max(clip.left()),
            center.y - galley.size().y / 2.,
        );
        if early {
            caption.rect_filled(
                Rect::from_min_size(at, galley.size()).expand2(vec2(6., 4.)),
                0.,
                INK,
            );
        }
        caption.galley(at, galley, WHITE);
        for idx in 0..if self.era == Era::W1 { 1 } else { 2 } {
            let btn = Rect::from_min_size(
                pos2(r.right() - sz * (idx + 1) as f32, r.top()),
                Vec2::splat(sz),
            );
            let result = ui.interact(btn, ui.id().with(("caption", child, idx)), Sense::click());
            paint(&p, btn, self.era.face());
            if !early {
                bevel(&p, btn.shrink(1.), result.is_pointer_button_down_on());
            }
            let c = btn.center();
            let dir = if idx == 0 { -1. } else { 1. };
            if self.era == Era::W1 {
                paint(&p, Rect::from_center_size(c, vec2(14., 12.)), WHITE);
                paint(
                    &p,
                    Rect::from_center_size(c + vec2(-4., 4.), vec2(10., 9.)),
                    INK,
                );
            } else if early {
                p.line_segment(
                    [c + vec2(0., -7. * dir), c + vec2(0., 7. * dir)],
                    Stroke::new(2.0_f32, INK),
                );
                p.line(
                    vec![
                        c + vec2(-6., dir),
                        c + vec2(0., 7. * dir),
                        c + vec2(6., dir),
                    ],
                    Stroke::new(2.0_f32, INK),
                );
            } else {
                p.add(Shape::convex_polygon(
                    vec![
                        c + vec2(-5., -3. * dir),
                        c + vec2(0., 3. * dir),
                        c + vec2(5., -3. * dir),
                    ],
                    INK,
                    Stroke::NONE,
                ));
            }
            if result
                .on_hover_text(if idx == 0 {
                    "Maximize / Restore"
                } else {
                    "Minimize"
                })
                .clicked()
            {
                if idx == 0 {
                    self.wide = !self.wide;
                } else {
                    self.minimized = true;
                }
            }
        }
    }
    fn menu_actions(&mut self, ui: &mut Ui, v: &View, group: &str) {
        for a in v.actions.iter().filter(|a| a.group == group) {
            if ui
                .add_enabled(self.enabled(v, a), Button::new(&a.label).frame(false))
                .clicked()
            {
                ui.close();
                self.run(a);
            }
        }
    }
    fn menu_bar(&mut self, ui: &mut Ui, v: &View, r: Rect) {
        let early = self.era.early();
        paint(ui.painter(), r, self.era.menu());
        band(ui, r.shrink2(vec2(6., 1.)), |ui| {
            MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    self.menu_actions(ui, v, "Folder");
                    ui.separator();
                    self.menu_actions(ui, v, "Item");
                });
                if !early {
                    ui.menu_button("Disk", |ui| self.menu_actions(ui, v, "Drive"));
                    ui.menu_button("Tree", |ui| {
                        for (i, name) in v.breadcrumbs.iter().enumerate() {
                            if ui.button(name).clicked() {
                                ui.close();
                                self.act(Command {
                                    size: i as u64,
                                    ..Command::new("ancestor")
                                });
                            }
                        }
                    });
                }
                ui.menu_button("View", |ui| {
                    for (label, op) in [
                        ("Refresh    F5", "refresh"),
                        (
                            if self.login.is_some() {
                                "Documents"
                            } else {
                                if v.disk.sd { "SD card" } else { "SSD" }
                            },
                            "root",
                        ),
                        ("Trash", "bin"),
                        ("Clear filter", "search"),
                    ] {
                        if op == "bin" && self.login.is_some() {
                            continue;
                        }
                        if ui.button(label).clicked() {
                            ui.close();
                            self.act(Command::new(op));
                        }
                    }
                });
                if early {
                    ui.menu_button("Special", |ui| self.menu_actions(ui, v, "Drive"));
                } else {
                    ui.menu_button("Options", |ui| self.picker(ui));
                    ui.menu_button("Window", |ui| {
                        if ui.button("Minimize").clicked() {
                            ui.close();
                            self.minimized = true;
                        }
                        if ui.button("Maximize / Restore").clicked() {
                            ui.close();
                            self.wide = !self.wide;
                        }
                    });
                }
                ui.menu_button("Help", |ui| {
                    ui.label("Shoji File Manager");
                    ui.label("Double-click to open. Use File for transfers.");
                    ui.label("Ctrl+1 / 2 / 3 / 4 changes the display style.");
                });
            });
        });
    }
    fn tools(&mut self, ui: &mut Ui, v: &View, r: Rect) {
        let era = self.era;
        paint(ui.painter(), r, era.face());
        band(ui, r.shrink2(vec2(7., 2.)), |ui| {
            let volumes = if self.login.is_some() {
                [("R:", "root", true), ("Logout", "logout", false)]
            } else {
                [
                    (if v.disk.sd { "D:" } else { "S:" }, "root", !v.trash),
                    ("Trash", "bin", v.trash),
                ]
            };
            for (label, op, active) in volumes {
                let (rect, res) = ui.allocate_exact_size(
                    vec2(if op == "root" { 77. } else { 62. }, 25.),
                    Sense::click(),
                );
                let p = ui.painter();
                let fg = if active { WHITE } else { INK };
                paint(
                    p,
                    rect,
                    if active {
                        if era.early() { INK } else { DEEP }
                    } else {
                        era.face()
                    },
                );
                p.text(
                    rect.left_center() + vec2(6., 0.),
                    Align2::LEFT_CENTER,
                    label,
                    era.font(),
                    fg,
                );
                if op == "root" {
                    let c = rect.right_center() - vec2(22., 0.);
                    p.rect_stroke(
                        Rect::from_center_size(c, vec2(34., 15.)),
                        0.,
                        Stroke::new(1.0_f32, fg),
                        StrokeKind::Inside,
                    );
                    p.line_segment(
                        [c - vec2(12., 0.), c + vec2(12., 0.)],
                        Stroke::new(1.0_f32, fg),
                    );
                    p.rect_filled(Rect::from_center_size(c, vec2(7., 3.)), 0., fg);
                }
                if res.clicked() {
                    self.act(Command::new(op));
                }
            }
            if era.control(ui, "Up", v.breadcrumbs.len() > 1).clicked() {
                self.act(Command {
                    size: v.breadcrumbs.len().saturating_sub(2) as u64,
                    ..Command::new("ancestor")
                });
            }
            if !era.early() {
                for a in v.actions.iter().filter(|a| {
                    matches!(
                        a.op.as_str(),
                        "mkdir" | "upload" | "download" | "copy" | "paste"
                    )
                }) {
                    if button(ui, &a.label, self.enabled(v, a)).clicked() {
                        self.run(a);
                    }
                }
            } else {
                let path = dos_path(v, self.login.is_some());
                ui.add_sized(
                    [ui.available_width() - 314., 24.],
                    Label::new(path.to_uppercase()).truncate(),
                )
                .on_hover_text(path);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if era.control(ui, "Find", v.disk.mounted).clicked() {
                    self.act(Command::new("search").with(&self.search));
                }
                let response = ui.add(
                    TextEdit::singleline(&mut self.search)
                        .desired_width(135.)
                        .hint_text("Filter by name"),
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.act(Command::new("search").with(&self.search));
                }
                if !v.filter.is_empty() && era.control(ui, "Clear", true).clicked() {
                    self.act(Command::new("search"));
                }
            });
        });
    }
    fn tree(&mut self, ui: &mut Ui, v: &View, r: Rect) {
        paint(ui.painter(), r, WHITE);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(r.shrink(4.))
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.shrink_clip_rect(r.shrink(2.));
                ScrollArea::vertical().id_salt("tree").show(ui, |ui| {
                    let depth = v.breadcrumbs.len();
                    let folders = v
                        .rows
                        .iter()
                        .filter(|e| e.folder && !v.trash)
                        .map(|e| &e.name);
                    for (i, name) in v.breadcrumbs.iter().chain(folders).enumerate() {
                        let indent = i.min(depth).min(6) as f32 * 16.;
                        let (line, res) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 21.), Sense::click());
                        let p = ui.painter();
                        let at = line.left_center() + vec2(indent, 0.);
                        if i > 0 {
                            p.line(vec![at - vec2(9., 17.), at - vec2(9., 0.), at], EDGE);
                        }
                        icon(ui, at - vec2(0., 11.), "folder");
                        let current = i + 1 == depth;
                        let label = line.with_min_x(at.x + 26.);
                        if current || res.hovered() {
                            p.rect_filled(label, 0., if current { DEEP } else { GRAY });
                        }
                        p.with_clip_rect(label).text(
                            label.left_center() + vec2(3., 0.),
                            Align2::LEFT_CENTER,
                            if i == 0 && self.login.is_none() {
                                if v.disk.sd { "D:\\" } else { "S:\\" }
                            } else {
                                name
                            },
                            self.era.font(),
                            if current { WHITE } else { INK },
                        );
                        if res.clicked() {
                            self.act(if i < depth {
                                Command {
                                    size: i as u64,
                                    ..Command::new("ancestor")
                                }
                            } else {
                                Command::item("open", name)
                            });
                        }
                    }
                });
            },
        );
    }
    fn listing(&mut self, ui: &mut Ui, v: &View, r: Rect) {
        let early = self.era.early();
        paint(ui.painter(), r, WHITE);
        let r = r.shrink(6.);
        if v.rows.is_empty() {
            let message = if !v.disk.mounted {
                "Volume ejected. Mount from the drive menu."
            } else if v.filter.is_empty() {
                "Empty folder"
            } else {
                "No matching names"
            };
            ui.painter()
                .text(r.min, Align2::LEFT_TOP, message, self.era.font(), INK);
            return;
        }
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(r)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.shrink_clip_rect(r);
                ScrollArea::both()
                    .id_salt(("columns", &v.path, v.page, &v.filter))
                    .show(ui, |ui| {
                        let height = if early { 22. } else { 25. };
                        let count = ((r.height() - 16.) / height).floor().max(1.) as usize;
                        let width = if early { 220. } else { 202. };
                        let origin = ui.cursor().min;
                        ui.allocate_space(vec2(
                            width * v.rows.len().div_ceil(count) as f32,
                            count.min(v.rows.len()) as f32 * height,
                        ));
                        for (i, row) in v.rows.iter().enumerate() {
                            let cell = Rect::from_min_size(
                                origin
                                    + vec2((i / count) as f32 * width, (i % count) as f32 * height),
                                vec2(width - 6., height),
                            );
                            let res = ui.interact(cell, ui.id().with(i), Sense::click());
                            if res.double_clicked() && !v.trash && self.selected == row.name {
                                self.act(Command::item("open", &row.name));
                            }
                            if res.clicked() {
                                self.selected = row.name.clone();
                            }
                            let active = self.selected == row.name;
                            let label = if early {
                                cell
                            } else {
                                cell.with_min_x(cell.min.x + 26.)
                            };
                            if !early {
                                icon(
                                    ui,
                                    cell.min + vec2(1., 1.),
                                    if row.folder { "folder" } else { "file" },
                                );
                            }
                            let p = ui.painter().with_clip_rect(label);
                            if active || res.hovered() {
                                p.rect_filled(
                                    label,
                                    0.,
                                    if active {
                                        if early { INK } else { DEEP }
                                    } else {
                                        Color32::from_gray(225)
                                    },
                                );
                            }
                            let name = if early {
                                let name = row.name.to_uppercase();
                                if row.folder {
                                    format!("[{name}]")
                                } else {
                                    name
                                }
                            } else {
                                row.name.clone()
                            };
                            p.text(
                                label.left_center() + vec2(3., 0.),
                                Align2::LEFT_CENTER,
                                name,
                                self.era.font(),
                                if active { WHITE } else { INK },
                            );
                            res.on_hover_text(format!(
                                "{}    {}",
                                row.name,
                                if row.folder {
                                    "Folder".into()
                                } else {
                                    bytes(row.bytes)
                                }
                            ));
                        }
                    });
            },
        );
    }
    fn footer(&mut self, ui: &mut Ui, v: &View, r: Rect) {
        let era = self.era;
        let color = match era {
            Era::W1 => Color32::from_rgb(255, 85, 85),
            Era::W2 => WHITE,
            _ => GRAY,
        };
        paint(ui.painter(), r, color);
        band(ui, r.shrink2(vec2(3., 1.)), |ui| {
            if era
                .control(ui, "◀", v.page > 0)
                .on_hover_text("Previous page")
                .clicked()
            {
                self.act(Command::new("prev"));
            }
            let pages = v.total.div_ceil(PAGE).max(1);
            let info = format!(
                "{} items   {}/{}   {} free   {}",
                v.total,
                v.page + 1,
                pages,
                bytes(v.disk.free),
                if v.disk.read_only { "READ ONLY" } else { "" }
            );
            ui.label(info);
            let status = if !v.clipboard.is_empty() {
                &v.clipboard
            } else if !v.disk.scan.is_empty() && self.status == "Ready" {
                &v.disk.scan
            } else {
                &self.status
            };
            ui.add_sized(
                [ui.available_width() - 44., 24.],
                Label::new(status).truncate(),
            )
            .on_hover_text(status);
            if era
                .control(ui, "▶", v.page + 1 < pages)
                .on_hover_text("Next page")
                .clicked()
            {
                self.act(Command::new("next"));
            }
        });
    }
    pub(super) fn retro(&mut self, ui: &mut Ui, v: &View) {
        let era = self.era;
        let rect = ui.max_rect();
        if era != Era::W1 {
            ui.painter()
                .rect_filled(rect.translate(vec2(5., 5.)), 0., INK);
        }
        paint(ui.painter(), rect, era.face());
        if era == Era::W2 {
            stipple(ui.painter(), rect);
        }
        let mut body = rect.shrink(match era {
            Era::W1 => 1.,
            Era::W2 => 6.,
            _ => 4.,
        });
        let title = if self.login.is_some() {
            &v.title
        } else if era.early() {
            "Shoji Executive"
        } else {
            "File Manager"
        };
        let source = if self.login.is_some() {
            "remoteStorage"
        } else if v.disk.on_device {
            "Chonkster • ESP32-P4"
        } else {
            "Simulator"
        };
        if !fusuma::embedded(ui.ctx()) {
            self.caption(
                ui,
                body.with_max_y(body.top() + 28.),
                &format!("{title}  —  {source}"),
                false,
            );
            body.min.y += 28.;
        }
        ui.add_enabled_ui(!self.busy, |ui| {
            self.menu_bar(ui, v, body.with_max_y(body.top() + 29.));
            body.min.y += 29.;
            self.tools(ui, v, body.with_max_y(body.top() + 37.));
            body.min.y += 37.;
            self.footer(ui, v, body.with_min_y(body.bottom() - 30.));
            body.max.y -= 30.;
            if era.early() {
                self.listing(ui, v, body);
            } else {
                paint(ui.painter(), body, WHITE);
                let mut child = body.shrink2(vec2(11., 9.));
                paint(ui.painter(), child, GRAY);
                bevel(ui.painter(), child.shrink(1.), false);
                child = child.shrink(4.);
                self.caption(
                    ui,
                    child.with_max_y(child.top() + 25.),
                    &format!("{}*.*  -  [SHOJI]", dos_path(v, self.login.is_some())),
                    true,
                );
                child.min.y += 25.;
                self.tree(ui, v, child.with_max_x(child.left() + 209.));
                self.listing(ui, v, child.with_min_x(child.left() + 212.));
            }
        });
    }
}
fn dos_path(v: &View, remote: bool) -> String {
    let mut path = if remote {
        "R:\\".to_owned()
    } else if v.disk.sd {
        if v.trash { "D:\\Trash\\" } else { "D:\\" }.to_owned()
    } else if v.trash {
        "S:\\Trash\\".to_owned()
    } else {
        "S:\\".to_owned()
    };
    for part in v.breadcrumbs.iter().skip(1) {
        path.push_str(part);
        path.push('\\');
    }
    path
}
