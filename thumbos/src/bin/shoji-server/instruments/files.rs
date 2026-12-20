use super::*;
use std::collections::{BTreeMap, VecDeque};
use thumbos::{desk, maintenance::Page, player, protocol::Row};

#[derive(Default)]
pub(super) struct Listing {
    root: String,
    rows: Vec<Row>,
    warning: String,
}
pub(super) struct Files {
    list: Listing,
    path: String,
    selected: String,
    report: String,
    search: String,
    ext: String,
    min: u64,
    max: u64,
    since: String,
    initial: bool,
    photos: VecDeque<(String, TextureHandle)>,
    playing: bool,
    last: Instant,
    hash: String,
    offset: usize,
}
impl Default for Files {
    fn default() -> Self {
        Self {
            list: Default::default(),
            path: "/flash".into(),
            selected: String::new(),
            report: String::new(),
            search: String::new(),
            ext: String::new(),
            min: 0,
            max: 0,
            since: String::new(),
            initial: true,
            photos: VecDeque::new(),
            playing: false,
            last: Instant::now(),
            hash: String::new(),
            offset: 0,
        }
    }
}
fn walk(
    root: String,
    recursive: bool,
    stop: Arc<AtomicBool>,
    mut read: impl FnMut(&str) -> Result<Vec<Row>>,
) -> Result<Listing> {
    let mut pending = VecDeque::from([root.clone()]);
    let mut n = 0;
    let now = Instant::now();
    let mut out = Listing {
        root: root.clone(),
        ..Default::default()
    };
    while let Some(path) = pending.pop_front() {
        if stop.load(Ordering::Relaxed) || n >= 96 || now.elapsed() > Duration::from_secs(60) {
            out.warning = "Partial scan • stopped at a folder boundary".into();
            break;
        }
        n += 1;
        let entries = match read(&path) {
            Ok(v) => v,
            Err(e) if n == 1 => return Err(e),
            Err(_) => {
                out.warning = format!("Partial scan • could not read {path}");
                continue;
            }
        };
        for mut e in entries {
            thumbos::storage::valid(&e.name)?;
            let full = desk::resolve(&path, &e.name)?;
            if e.folder && recursive {
                pending.push_back(full.clone());
            }
            e.name = full[root.len() + 1..].to_string();
            out.rows.push(e);
            if out.rows.len() >= 5000 {
                out.warning = "Partial scan • 5,000 entry limit".into();
                return Ok(out);
            }
        }
    }
    Ok(out)
}
fn aggregate(rows: &[Row]) -> Vec<(String, u64, bool)> {
    let mut groups = BTreeMap::new();
    for r in rows {
        let key = r.name.split('/').next().unwrap_or_default();
        let g = groups.entry(key).or_insert((0u64, false));
        g.0 = g.0.saturating_add(r.bytes);
        g.1 |= r.folder || r.name.contains('/');
    }
    let mut out = groups
        .into_iter()
        .map(|(k, (b, f))| (k.to_owned(), b, f))
        .collect::<Vec<_>>();
    out.sort_by_key(|v| std::cmp::Reverse(v.1));
    out
}
fn map_rects(weights: &[u64], area: Rect, out: &mut Vec<Rect>) {
    if weights.len() <= 1 {
        if !weights.is_empty() {
            out.push(area);
        }
        return;
    }
    let total = weights.iter().map(|x| *x as f64).sum::<f64>();
    let mut sum = 0.;
    let mut i = 0;
    while i < weights.len() - 1 && sum < total / 2. {
        sum += weights[i] as f64;
        i += 1;
    }
    let f = (sum / total) as f32;
    let (a, b) = if area.width() > area.height() {
        let x = area.left() + area.width() * f;
        (area.with_max_x(x), area.with_min_x(x))
    } else {
        let y = area.top() + area.height() * f;
        (area.with_max_y(y), area.with_min_y(y))
    };
    map_rects(&weights[..i], a, out);
    map_rects(&weights[i..], b, out);
}
fn iso(t: u64) -> String {
    time::OffsetDateTime::from_unix_timestamp(t as i64)
        .map(|v| v.date().to_string())
        .unwrap_or_default()
}
fn photo(row: &Row) -> bool {
    !row.folder
        && matches!(
            row.name
                .rsplit('.')
                .next()
                .unwrap_or("")
                .to_lowercase()
                .as_str(),
            "png" | "jpg" | "jpeg"
        )
}
fn partials(volume: &str, offset: usize) -> Result<Data> {
    let client = player::client(player::file_address()?)?;
    let page: Page = client
        .post(format!("{}/maintenance", player::BASE))
        .bearer_auth(player::setting("owner.token")?)
        .header("X-ThumbOS", "1")
        .timeout(Duration::from_secs(18))
        .json(&json!({"action":"list","volume":volume,"offset":offset}))
        .send()?
        .error_for_status()?
        .json()?;
    let mut report = format!(
        "Inactive uploads    •    page {}{}\n",
        offset / 24 + 1,
        if page.more { "   (more available)" } else { "" }
    );
    let mut found = false;
    for e in page.items.into_iter().filter(|e| !e.revision) {
        report += &format!("{}    {}\n", e.label, bytes(e.bytes));
        found = true;
    }
    if !found {
        report += "None on this page.";
    }
    Ok(Data::Report(report))
}
impl Files {
    pub fn sample(&mut self, ctx: &Context) {
        self.initial = false;
        self.list.root = self.path.clone();
        for (i, (name, n)) in [
            ("Photos/Winter.jpg", 45),
            ("Photos/Orchard.jpg", 37),
            ("Notes/Reading list.txt", 4),
            ("Music/Radio.wav", 83),
            ("Manual.pdf", 35),
            ("welcome.txt", 12),
            ("Charts/Room.png", 18),
            ("backup.zip", 55),
        ]
        .iter()
        .enumerate()
        {
            self.list.rows.push(Row {
                name: name.to_string(),
                bytes: n * 1024,
                modified: 1797000000 + i as u64 * 100000,
                revision: String::new(),
                folder: false,
            });
        }
        for (i, r) in self.list.rows.iter().filter(|r| photo(r)).enumerate() {
            let mut image = ColorImage::filled([320, 180], Color32::from_rgb(125, 194, 223));
            for y in 0..180 {
                for x in 0..320 {
                    let d = ((x as f32 / 45.) + i as f32 * 2.).sin();
                    let h = 105. + d * 27.;
                    if (x as i32 - 235).pow(2) + (y as i32 - 46).pow(2) < 490 {
                        image[(x, y)] = Color32::LIGHT_YELLOW;
                    }
                    if y as f32 > h {
                        image[(x, y)] = Color32::from_rgb(49, 108, 107);
                    }
                    if y as f32 > 145. - d * 16. {
                        image[(x, y)] = if i == 0 {
                            WHITE
                        } else {
                            Color32::from_rgb(140, 177, 72)
                        };
                    }
                }
            }
            self.photos.push_back((
                r.name.clone(),
                ctx.load_texture(&r.name, image, Default::default()),
            ));
        }
        self.selected = self.photos[0].0.clone();
    }
    pub fn failed(&mut self) {
        self.playing = false;
    }
    pub fn report(&mut self, msg: String, w: &mut Work) {
        self.report = msg;
        w.status = "Read-only inspection completed.".into();
    }
    pub fn picture(&mut self, ctx: &Context, path: String, image: ColorImage, w: &mut Work) {
        self.selected = path.clone();
        w.status = path.clone();
        self.photos.push_back((
            path.clone(),
            ctx.load_texture(path, image, Default::default()),
        ));
        if self.photos.len() > 5 {
            self.photos.pop_front();
        }
        self.last = Instant::now();
    }
    pub fn accept(&mut self, list: Listing, w: &mut Work) {
        self.path = list.root.clone();
        self.selected.clear();
        self.report.clear();
        self.photos.clear();
        self.offset = 0;
        self.hash.clear();
        w.status = format!(
            "{}   ·   {} entries   {}",
            self.path,
            list.rows.len(),
            list.warning
        );
        self.list = list;
    }
    fn scan(&mut self, w: &mut Work, path: String, flag: &str) {
        let recursive = matches!(flag, "--map" | "--find");
        self.playing = false;
        w.run("Reading directory…", move |stop| {
            let board = Board::connect()?;
            Ok(Data::Listing(walk(path, recursive, stop, |p| {
                board.list(p)
            })?))
        });
    }
    fn open(&mut self, w: &mut Work, path: String) {
        self.last = Instant::now();
        if self.photos.iter().any(|(n, _)| n == &path) {
            self.selected = path;
            return;
        }
        let full = format!("{}/{path}", self.path);
        w.run("Loading image…", move |_| {
            let data = Board::connect()?.binary(&full, 8 * 1024 * 1024)?;
            Ok(Data::Picture(path, decode(&data)?))
        });
    }
    pub fn ui(&mut self, ui: &mut Ui, flag: &str, w: &mut Work) {
        if self.initial {
            self.initial = false;
            self.scan(w, self.path.clone(), flag);
        }
        let idle = !w.busy();
        ui.horizontal_wrapped(|ui| {
            for (v, t) in [("/flash", "Flash"), ("/sd", "SD card")] {
                if button(ui, t, idle).clicked() {
                    self.scan(w, v.into(), flag);
                }
            }
            let parent = self.path.rsplit_once('/').unwrap().0;
            if button(ui, "Up", idle && !parent.is_empty()).clicked() {
                self.scan(w, parent.into(), flag);
            }
            if button(ui, "Refresh", idle).clicked() {
                self.scan(w, self.path.clone(), flag);
            }
            if !idle && click(ui, "Stop") {
                w.stop.store(true, Ordering::Relaxed);
                self.playing = false;
            }
            ui.monospace(&self.path);
        });
        ui.separator();
        if flag == "--find" {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.search)
                        .hint_text("Name or path")
                        .desired_width(180.),
                );
                ui.add(
                    TextEdit::singleline(&mut self.ext)
                        .hint_text("Extension")
                        .desired_width(90.),
                );
                ui.add(
                    TextEdit::singleline(&mut self.since)
                        .hint_text("Since YYYY-MM-DD")
                        .desired_width(145.),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Size in KiB");
                ui.add(DragValue::new(&mut self.min).prefix("Min "));
                ui.add(DragValue::new(&mut self.max).prefix("Max "));
                ui.label("0 means no limit");
            });
        }
        if flag == "--doctor" {
            ui.horizontal_wrapped(|ui| {
                for (label, offset) in [
                    ("Incomplete uploads", 0),
                    ("Previous page", self.offset.saturating_sub(24)),
                    ("Next page", self.offset + 24),
                ] {
                    let enabled = match label {
                        "Next page" => self.report.contains("(more available)"),
                        "Previous page" => self.offset > 0,
                        _ => true,
                    };
                    if button(ui, label, idle && enabled).clicked() {
                        self.offset = offset;
                        let v = self.path.split('/').nth(1).unwrap().to_owned();
                        w.run("Inspecting upload stages…", move |_| partials(&v, offset));
                    }
                }
            });
        }
        if flag == "--map" {
            self.map(ui, w);
            return;
        }
        let mut target = None;
        let q = self.search.trim().to_lowercase();
        let ext = self.ext.trim().trim_start_matches('.').to_lowercase();
        let photos = self
            .list
            .rows
            .iter()
            .filter(|r| photo(r))
            .map(|r| r.name.clone())
            .collect::<Vec<_>>();
        ui.columns(2, |cols| {
            ScrollArea::vertical()
                .id_salt(("entries", &self.path))
                .show(&mut cols[0], |ui| {
                    let mut matches = 0;
                    for r in &self.list.rows {
                        if flag == "--album" && !photo(r) && !r.folder {
                            continue;
                        }
                        let name = r.name.to_lowercase();
                        if !name.contains(&q)
                            || (!ext.is_empty() && !name.ends_with(&format!(".{ext}")))
                            || r.bytes < self.min.saturating_mul(1024)
                            || (self.max != 0 && r.bytes > self.max.saturating_mul(1024))
                            || iso(r.modified) < self.since
                        {
                            continue;
                        }
                        matches += 1;
                        if flag == "--album"
                            && let Some((_, tex)) = self.photos.iter().find(|(n, _)| n == &r.name)
                        {
                            if ui
                                .add(egui::Button::image_and_text(
                                    egui::Image::new(tex).max_size(vec2(84., 52.)),
                                    &r.name,
                                ))
                                .clicked()
                            {
                                target = Some(r.clone());
                            }
                        } else if row(
                            ui,
                            &r.name,
                            &format!(
                                "{}    {}",
                                if r.folder {
                                    "Folder".into()
                                } else {
                                    bytes(r.bytes)
                                },
                                iso(r.modified)
                            ),
                            r.name == self.selected,
                            NAVY,
                            Some(if r.folder { "folder" } else { "disk" }),
                        )
                        .clicked()
                        {
                            target = Some(r.clone());
                        }
                    }
                    if matches == 0 {
                        ui.label("No matching entries.");
                    }
                });
            let ui = &mut cols[1];
            if flag == "--album" {
                let mut next = None;
                ui.horizontal_wrapped(|ui| {
                    let pos = photos.iter().position(|n| n == &self.selected);
                    if button(ui, "Previous", idle && !photos.is_empty()).clicked() {
                        next = Some((pos.unwrap_or(0) + photos.len() - 1) % photos.len());
                    }
                    if button(ui, "Next", idle && !photos.is_empty()).clicked() {
                        next = Some(pos.map_or(0, |i| (i + 1) % photos.len()));
                    }
                    if button(
                        ui,
                        if self.playing { "Stop" } else { "Slideshow" },
                        !photos.is_empty(),
                    )
                    .clicked()
                    {
                        self.playing = !self.playing;
                        self.last = Instant::now() - Duration::from_secs(6);
                    }
                    if self.playing && !photos.is_empty() {
                        ui.ctx().request_repaint_after(Duration::from_millis(250));
                        if idle && self.last.elapsed().as_secs() >= 5 {
                            next = Some(pos.map_or(0, |i| (i + 1) % photos.len()));
                        }
                    }
                });
                if let Some(i) = next {
                    self.open(w, photos[i].clone());
                }
                if let Some((_, tex)) = self.photos.iter().find(|(n, _)| n == &self.selected) {
                    ui.label(&self.selected);
                    ui.add(egui::Image::new(tex).max_size(ui.available_size()));
                } else {
                    ui.label("Select a JPEG or PNG up to 8 MiB. Thumbnails appear as you browse.");
                }
                return;
            }
            ScrollArea::vertical().id_salt("info").show(ui, |ui| {
                if let Some(r) = self.list.rows.iter().find(|r| r.name == self.selected) {
                    let full = format!("{}/{}", self.path, r.name);
                    ui.strong(&r.name);
                    ui.label(&full);
                    ui.label(format!(
                        "{}    •    {} UTC",
                        bytes(r.bytes),
                        iso(r.modified)
                    ));
                    if click(ui, "Copy path") {
                        ui.ctx().copy_text(full.clone());
                    }
                    if flag == "--doctor" {
                        let ok = r.bytes <= 8 * 1024 * 1024;
                        if button(ui, "Check readability and SHA-256", idle && ok).clicked() {
                            let n = r.bytes;
                            let expected = self.hash.trim().to_lowercase();
                            w.run("Reading selected file…", move |_| {
                                let data = Board::connect()?.binary(&full, 8 * 1024 * 1024)?;
                                if data.len() as u64 != n {
                                    return Err("Size changed or read incomplete.".into());
                                }
                                let digest = desk::digest(&data);
                                let result = if expected.is_empty() {
                                    "Readable"
                                } else if expected == digest {
                                    "Checksum matches"
                                } else {
                                    "CHECKSUM MISMATCH"
                                };
                                Ok(Data::Report(format!("{result}  •  {n} bytes\n{digest}")))
                            });
                        }
                        ui.add(
                            TextEdit::singleline(&mut self.hash)
                                .hint_text("Optional expected SHA-256"),
                        );
                        if !ok {
                            ui.label("Choose a file up to 8 MiB for a quick check.");
                        }
                    }
                } else {
                    ui.label("Select a file for details. Click a folder to open it.");
                }
                if !self.report.is_empty() {
                    ui.separator();
                    ui.monospace(&self.report);
                }
            });
        });
        if let Some(r) = target
            && idle
        {
            if r.folder {
                self.scan(w, format!("{}/{}", self.path, r.name), flag);
            } else if flag == "--album" {
                self.open(w, r.name);
            } else {
                self.selected = r.name;
                self.report.clear();
                self.hash.clear();
            }
        }
    }
    fn map(&mut self, ui: &mut Ui, w: &mut Work) {
        let groups = aggregate(&self.list.rows);
        let weights = groups
            .iter()
            .map(|v| v.1)
            .take_while(|n| *n > 0)
            .collect::<Vec<_>>();
        ui.label(format!("{} in listed files    •    Open a folder to zoom in. Empty folders appear in the list.",bytes(weights.iter().sum())));
        let mut selected = None;
        let area = ui.available_rect_before_wrap();
        let map = area.with_max_x(area.right() - 240.);
        let mut cells = vec![];
        map_rects(&weights, map, &mut cells);
        for (i, r) in cells.iter().enumerate() {
            if r.width() < 2. || r.height() < 2. {
                continue;
            }
            let (name, size, _) = &groups[i];
            let response = ui.interact(*r, Id::new(("area", i)), Sense::click());
            if response.clicked() {
                selected = Some(i);
            }
            let color = if response.hovered() || &self.selected == name {
                NAVY
            } else {
                [
                    TEAL,
                    Color32::from_rgb(61, 89, 157),
                    Color32::from_rgb(132, 63, 100),
                    Color32::from_rgb(77, 115, 63),
                    Color32::from_rgb(122, 83, 45),
                ][i % 5]
            };
            let p = ui.painter().with_clip_rect(r.shrink(1.));
            p.rect_filled(*r, 0., color);
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{name}\n{}", bytes(*size)),
                FontId::proportional(15.),
                WHITE,
            );
            response.on_hover_text(format!("{name}  {}", bytes(*size)));
        }
        ui.scope_builder(
            UiBuilder::new().max_rect(area.with_min_x(map.right() + 8.)),
            |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for (i, (name, size, folder)) in groups.iter().enumerate() {
                        if row(
                            ui,
                            name,
                            &bytes(*size),
                            *name == self.selected,
                            NAVY,
                            Some(if *folder { "folder" } else { "disk" }),
                        )
                        .clicked()
                        {
                            selected = Some(i);
                        }
                    }
                });
            },
        );
        if let Some(i) = selected {
            let (name, _, folder) = &groups[i];
            if *folder {
                self.scan(w, format!("{}/{}", self.path, name), "--map");
            } else {
                self.selected = name.clone();
                w.status = format!("{}/{}", self.path, name);
            }
        }
    }
}
#[test]
fn bounded_scan_and_treemap() {
    let l = walk("/flash".into(), true, Default::default(), |p| {
        Ok(if p == "/flash" {
            vec![Row {
                name: "dir".into(),
                folder: true,
                revision: String::new(),
                modified: 0,
                bytes: 0,
            }]
        } else {
            vec![Row {
                name: "a".into(),
                folder: false,
                revision: String::new(),
                modified: 0,
                bytes: 20,
            }]
        })
    })
    .unwrap();
    assert_eq!(aggregate(&l.rows), vec![("dir".into(), 20, true)]);
    let mut v = vec![];
    map_rects(
        &[3, 2, 1],
        Rect::from_min_size(Pos2::ZERO, vec2(60., 60.)),
        &mut v,
    );
    assert_eq!(v.len(), 3);
    assert_eq!(v[0].area(), 1800.);
}
