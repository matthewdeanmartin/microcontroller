use super::*;
use admin::*;
use reqwest::blocking::Body;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc,
    },
};
use thumbos::{
    player,
    sync::{self, Progress},
    transport::Result,
};

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
enum Destination {
    Private,
    Shared,
    Sd,
    Flash,
}
impl Destination {
    fn label(self) -> &'static str {
        match self {
            Self::Private => "matt · Restricted",
            Self::Shared => "Public · Media",
            Self::Sd => "SD · D:/",
            Self::Flash => "Flash · S:/",
        }
    }
    fn library(self) -> bool {
        matches!(self, Self::Private | Self::Shared)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
enum State {
    Queued,
    Running,
    Paused,
    Cancelled,
    Done,
    Failed,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Item {
    modified: Option<std::time::SystemTime>,
    path: PathBuf,
    target: Destination,
    usb: bool,
    size: u64,
    done: u64,
    state: State,
    detail: String,
}
impl Item {
    fn name(&self, reveal: bool) -> String {
        if self.target == Destination::Private && !reveal {
            return "Restricted video".into();
        }
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}
enum Message {
    Progress(Progress),
    Finish(std::result::Result<(), String>),
}
struct Active {
    index: usize,
    signal: Arc<AtomicU8>,
    updates: Receiver<Message>,
}
const CONTINUE: u8 = 0;
const PAUSE: u8 = 1;
const CANCEL: u8 = 2;
struct Transfers {
    queue: Vec<Item>,
    active: Option<Active>,
    selected: Option<usize>,
    target: Destination,
    usb: bool,
    reveal: bool,
    running: bool,
    status: String,
    last: Option<Vec<(State, u64)>>,
    read_only: bool,
    _lock: Option<File>,
}
impl Default for Transfers {
    fn default() -> Self {
        Self {
            queue: vec![],
            last: None,
            read_only: false,
            _lock: None,
            active: None,
            selected: None,
            target: Destination::Private,
            usb: false,
            reveal: false,
            running: false,
            status: "Choose a destination, add files, then select Start queue.".into(),
        }
    }
}

#[derive(Clone)]
struct Feedback {
    tx: Sender<Message>,
    signal: Arc<AtomicU8>,
}
impl Feedback {
    fn update(&self, p: Progress) -> bool {
        if self.signal.load(Ordering::Relaxed) != CONTINUE {
            return false;
        }
        matches!(p, Progress::Check) || self.tx.send(Message::Progress(p)).is_ok()
    }
}
struct Sending {
    file: File,
    done: u64,
    len: u64,
    feedback: Feedback,
    start: Instant,
    last: u64,
}
impl Read for Sending {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if !self.feedback.update(Progress::Check) {
            return Err(std::io::Error::other("Stopped"));
        }
        let n = self.file.read(b)?;
        self.done += n as u64;
        if self.done - self.last >= 65536 || self.done == self.len {
            self.last = self.done;
            self.feedback.update(Progress::Bytes(
                self.done,
                self.len,
                self.done as f64 / self.start.elapsed().as_secs_f64().max(0.001),
            ));
        }
        Ok(n)
    }
}
fn upload(
    path: PathBuf,
    expected: u64,
    dest: Destination,
    usb: bool,
    feedback: Feedback,
) -> Result<()> {
    if path.metadata()?.len() != expected {
        return Err("Local size changed. Add this file again.".into());
    }
    if dest.library() {
        let token = player::setting(if dest == Destination::Private {
            "matt-write.token"
        } else {
            "write.token"
        })?;
        let client = if usb { None } else { Some(player::connect()?) };
        return sync::sync_file(client.as_ref(), &token, &path, |p| feedback.update(p));
    }
    let client = player::client(player::file_address()?)?;
    let volume = if dest == Destination::Sd {
        "sd"
    } else {
        "flash"
    };
    let user = format!("{volume}-edit");
    let token = player::setting(&format!("{user}.token"))?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Unsupported filename")?;
    let mut f = File::open(&path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    feedback.update(Progress::Hashing);
    loop {
        if !feedback.update(Progress::Check) {
            return Err("Stopped".into());
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    let sha = format!("{:x}", hash.finalize());
    let body = Sending {
        file: File::open(&path)?,
        done: 0,
        len: expected,
        feedback,
        start: Instant::now(),
        last: 0,
    };
    let r = client
        .put(format!("{}/api/v1/{volume}/files", player::BASE))
        .query(&[("path", name)])
        .basic_auth(user, Some(token))
        .header("X-ThumbOS", "1")
        .header("X-SHA256", &sha)
        .body(Body::sized(body, expected))
        .send()
        .map_err(reqwest::Error::without_url)?;
    if !r.status().is_success() {
        return Err(format!(
            "Upload refused ({}) · Check name, space and protection",
            r.status()
        )
        .into());
    }
    let reply = r
        .json::<serde_json::Value>()
        .map_err(reqwest::Error::without_url)?;
    if reply["sha256"] != sha || reply["bytes"] != expected {
        return Err("Checksum mismatch".into());
    }
    Ok(())
}
const QUEUE: &str = "transfers.json";
impl Transfers {
    fn restore(data: &[u8]) -> Result<Self> {
        let mut queue: Vec<Item> = serde_json::from_slice(data)?;
        for q in &mut queue {
            if q.done > q.size
                || q.size > i32::MAX as u64
                || !q.path.is_absolute()
                || (q.usb && !q.target.library())
            {
                return Err("Invalid saved queue".into());
            }
            if q.state == State::Running {
                q.state = State::Paused;
                q.detail = "Interrupted · Select Resume / Retry".into();
            }
            if !q.target.library() && q.state != State::Done {
                q.done = 0;
            }
        }
        let selected = queue.iter().position(|i| i.state == State::Paused);
        let mut app = Self {
            queue,
            selected,
            ..Self::default()
        };
        if !app.queue.is_empty() {
            app.status = "Queue restored. Review destinations before starting.".into();
        }
        Ok(app)
    }
    fn load() -> Self {
        let lock = manager::lock("transfer-manager");
        if lock.is_err() {
            return Self {
                read_only: true,
                status: "Queue unavailable. Close the other Transfer Manager first.".into(),
                ..Self::default()
            };
        }
        let path = manager::home().join(QUEUE);
        let mut app = match std::fs::read(path) {
            Ok(data) => Self::restore(&data).unwrap_or_else(|_| Self {
                read_only: true,
                status: "Invalid transfers.json. The saved file was left untouched.".into(),
                ..Self::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => Self {
                read_only: true,
                status: e.to_string(),
                ..Self::default()
            },
        };
        app._lock = lock.ok();
        app
    }
    fn checkpoint(&mut self, closing: bool) {
        if self.read_only {
            return;
        }
        let next = self
            .queue
            .iter()
            .map(|q| (q.state, q.done / (4 * 1024 * 1024)))
            .collect::<Vec<_>>();
        if Some(&next) != self.last.as_ref() || (closing && !next.is_empty()) {
            match manager::save(QUEUE, &self.queue) {
                Ok(()) => self.last = Some(next),
                Err(e) => self.status = format!("Queue could not be saved. {e}"),
            }
        }
    }
    fn add(&mut self, path: PathBuf) {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            return;
        };
        if thumbos::storage::valid(name).is_err()
            || !path.is_file()
            || self.target.library() && thumbos::media::mime(name).is_none()
        {
            self.status =
                "Choose regular files. Media destinations accept supported video formats only."
                    .into();
            return;
        }
        if self.queue.iter().any(|q| {
            q.path == path
                && q.target == self.target
                && matches!(q.state, State::Queued | State::Running | State::Paused)
        }) {
            self.status = "Already in this queue.".into();
            return;
        }
        let Ok(meta) = path.metadata() else { return };
        if meta.len() > i32::MAX as u64 || meta.len() == 0 && self.target.library() {
            self.status = "File outside transfer limits. Maximum 2,147,483,647 bytes.".into();
            return;
        }
        self.queue.push(Item {
            modified: meta.modified().ok(),
            path,
            target: self.target,
            usb: self.usb && self.target.library(),
            size: meta.len(),
            done: 0,
            state: State::Queued,
            detail: "Queued".into(),
        });
        self.selected = Some(self.queue.len() - 1);
        self.status = format!(
            "Added to {}. Existing files are never replaced.",
            self.target.label()
        )
    }
    fn begin(&mut self) {
        let Some(index) = self.queue.iter().position(|q| q.state == State::Queued) else {
            self.running = false;
            self.status = if self.queue.iter().all(|i| i.state == State::Done) {
                "Queue complete. All files verified."
            } else {
                "Queue stopped. Review any paused or failed items."
            }
            .into();
            return;
        };
        let item = &mut self.queue[index];
        if item.modified.is_some()
            && item.path.metadata().and_then(|m| m.modified()).ok() != item.modified
        {
            item.state = State::Failed;
            item.detail =
                "Source missing or changed. Remove this row and add the file again.".into();
            return;
        }
        item.state = State::Running;
        item.detail = "Connecting…".into();
        let (path, len, target, usb) = (item.path.clone(), item.size, item.target, item.usb);
        let (tx, updates) = mpsc::channel();
        let signal = Arc::new(AtomicU8::new(CONTINUE));
        self.active = Some(Active {
            index,
            signal: signal.clone(),
            updates,
        });
        self.status = if usb {
            "USB transfer · Keep the cable connected."
        } else {
            "HTTPS transfer · Keep this window open."
        }
        .into();
        std::thread::spawn(move || {
            let result = upload(
                path,
                len,
                target,
                usb,
                Feedback {
                    tx: tx.clone(),
                    signal,
                },
            )
            .map_err(|e| e.to_string());
            let _ = tx.send(Message::Finish(result));
        });
    }
    fn poll(&mut self) {
        if let Some(active) = &self.active {
            let item = &mut self.queue[active.index];
            loop {
                let msg = match active.updates.try_recv() {
                    Ok(msg) => msg,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        Message::Finish(Err("Worker stopped. Select Retry.".into()))
                    }
                };
                match msg {
                    Message::Progress(p) => {
                        item.detail = match p {
                            Progress::Check => continue,
                            Progress::Hashing => "Hashing file…".into(),
                            Progress::Checking => "Checking SD copy…".into(),
                            Progress::Verifying => "Sending last block and verifying…".into(),
                            Progress::Bytes(pos, total, rate) => {
                                item.done = pos;
                                if rate > 0. {
                                    format!(
                                        "{:.1}% · {:.2} Mbit/s · {:.0}s left",
                                        100. * pos as f64 / total.max(1) as f64,
                                        rate * 0.000008,
                                        (total - pos) as f64 / rate
                                    )
                                } else {
                                    format!("Resuming at {pos} bytes")
                                }
                            }
                        }
                    }
                    Message::Finish(result) => {
                        let signal = active.signal.load(Ordering::Relaxed);
                        let (state, detail) = match result {
                            Ok(()) => {
                                item.done = item.size;
                                (State::Done, "Verified".into())
                            }
                            Err(_) if signal == CANCEL => (State::Cancelled, "Cancelled".into()),
                            Err(_) if signal == PAUSE => (State::Paused, "Paused".into()),
                            Err(e) => (State::Failed, e),
                        };
                        item.state = state;
                        item.detail = detail;
                        self.active = None;
                        break;
                    }
                }
            }
        }
        if self.running && self.active.is_none() {
            self.begin()
        }
    }
    fn stop(&mut self, how: u8) {
        if let Some(a) = &self.active {
            a.signal.store(how, Ordering::Relaxed);
            self.status = "Finishing the current block. A completed file stays verified.".into()
        }
        if how == PAUSE {
            self.running = false;
        }
    }
    fn content(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Send new files to");
            ComboBox::from_id_salt("dest")
                .selected_text(self.target.label())
                .show_ui(ui, |ui| {
                    for d in [
                        Destination::Private,
                        Destination::Shared,
                        Destination::Sd,
                        Destination::Flash,
                    ] {
                        ui.selectable_value(&mut self.target, d, d.label());
                    }
                });
            if self.target.library() {
                ui.checkbox(&mut self.usb, "USB")
                    .on_hover_text("Exclusive access to COM4. Close the USB bridge first.");
            }
            if button(ui, "Add files…", true).clicked()
                && let Some(files) = rfd::FileDialog::new().pick_files()
            {
                for file in files {
                    self.add(file);
                }
            }
            ui.checkbox(&mut self.reveal, "Show titles");
        });
        if self.target != Destination::Private {
            ui.colored_label(
                RED,
                "Shared destination · Files will be visible to other authorized users.",
            );
        }
        ui.separator();
        let queued = self
            .queue
            .iter()
            .filter(|i| i.state == State::Queued)
            .count();
        let done = self.queue.iter().filter(|i| i.state == State::Done).count();
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                "Start queue",
                !self.running && queued > 0 && self.active.is_none(),
            )
            .clicked()
            {
                self.running = true
            }
            if button(ui, "Pause", self.active.is_some()).clicked() {
                self.selected = self.active.as_ref().map(|a| a.index);
                self.stop(PAUSE)
            }
            let selected = self
                .selected
                .and_then(|i| self.queue.get(i))
                .map(|q| q.state);
            if button(
                ui,
                "Resume / Retry",
                matches!(
                    selected,
                    Some(State::Paused | State::Cancelled | State::Failed)
                ),
            )
            .clicked()
            {
                let item = &mut self.queue[self.selected.unwrap()];
                if !item.target.library() {
                    item.done = 0;
                }
                item.state = State::Queued;
                item.detail = "Queued".into();
                self.running = true;
            }
            if button(
                ui,
                "Cancel selected",
                matches!(
                    selected,
                    Some(State::Running | State::Queued | State::Paused)
                ),
            )
            .clicked()
            {
                if selected == Some(State::Running) {
                    self.stop(CANCEL)
                } else {
                    let item = &mut self.queue[self.selected.unwrap()];
                    item.state = State::Cancelled;
                    item.detail = "Cancelled".into();
                }
            }
            if button(
                ui,
                "Remove",
                self.active.is_none() && self.selected.is_some(),
            )
            .clicked()
                && let Some(i) = self.selected.take()
            {
                self.queue.remove(i);
                self.last = None;
            }
            if button(ui, "Clear finished", self.active.is_none()).clicked() {
                self.queue
                    .retain(|i| !matches!(i.state, State::Done | State::Cancelled));
                self.selected = None;
            }
        });
        let total: u64 = self.queue.iter().map(|q| q.size).sum();
        let sent: u64 = self.queue.iter().map(|q| q.done).sum();
        let fraction = sent as f32 / total.max(1) as f32;
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{done} verified    ·    {queued} queued    ·    {:.1} / {:.1} MiB",
                    sent as f64 / 1048576.,
                    total as f64 / 1048576.
                ))
                .color(NAVY),
            );
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 0., WHITE);
            bevel(p, rect, true);
            let inside = rect.shrink(3.);
            p.rect_filled(
                inside.with_max_x(inside.left() + fraction * inside.width()),
                0.,
                NAVY,
            );
        });
        section(ui, "Files");
        paper(ui, |ui| {
            if self.queue.is_empty() {
                ui.label("Drop files here from Explorer, or use Add files…");
            }
            for (i, q) in self.queue.iter().enumerate() {
                let detail = format!(
                    "{}   ·   {}   ·   {:.1} MiB   ·   {}",
                    q.target.label(),
                    if q.usb { "USB" } else { "Wi-Fi" },
                    q.size as f64 / 1048576.,
                    q.detail
                );
                if row(
                    ui,
                    &q.name(self.reveal),
                    &detail,
                    self.selected == Some(i),
                    match q.state {
                        State::Done => GREEN,
                        State::Failed => RED,
                        _ => NAVY,
                    },
                    Some("file"),
                )
                .on_hover_text(detail)
                .clicked()
                {
                    self.selected = Some(i);
                }
            }
        })
    }
}
impl eframe::App for Transfers {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.read_only {
            console(ctx, "Transfer Manager", &self.status, |ui| {
                ui.label(&self.status);
            });
            return;
        }
        self.poll();
        if self.active.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.stop(PAUSE);
        }
        for path in ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        }) {
            self.add(path);
        }
        console(
            ctx,
            "Transfer Manager    •    Chonkster",
            &self.status.clone(),
            |ui| self.content(ui),
        );
        self.checkpoint(ctx.input(|i| i.viewport().close_requested()));
        if self.active.is_some() || self.running {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}
pub(super) fn create() -> Box<dyn eframe::App> {
    Box::new(Transfers::load())
}
pub fn launch() -> eframe::Result {
    eframe::run_native(
        "Transfer Manager  —  Shoji",
        manager::options([880., 540.], [700., 420.]),
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(create())
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_hides_titles_rejects_empty_media_and_keeps_original_target() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.mp4");
        let mut app = Transfers::default();
        std::fs::write(&path, []).unwrap();
        app.add(path.clone());
        assert!(app.queue.is_empty());
        std::fs::write(&path, b"fixture").unwrap();
        app.add(path.clone());
        app.add(path.clone());
        assert_eq!(app.queue.len(), 1);
        app.target = Destination::Sd;
        app.usb = true;
        app.add(path);
        assert_eq!(app.queue.len(), 2);
        assert_eq!(app.queue[0].name(false), "Restricted video");
        assert_eq!(app.queue[0].name(true), "example.mp4");
        assert_eq!(app.queue[1].name(false), "example.mp4");
        assert!(!app.queue[1].usb);
    }
    #[test]
    fn queue_pause_cancel_verified_and_worker_loss() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.mp4");
        std::fs::write(&path, b"fixture").unwrap();
        for (action, success, expected) in [
            (PAUSE, false, State::Paused),
            (CANCEL, false, State::Cancelled),
            (PAUSE, true, State::Done),
            (CONTINUE, false, State::Failed),
        ] {
            let mut app = Transfers::default();
            app.add(path.clone());
            app.queue[0].state = State::Running;
            app.running = true;
            let (tx, updates) = mpsc::channel();
            app.active = Some(Active {
                index: 0,
                signal: Arc::new(AtomicU8::new(CONTINUE)),
                updates,
            });
            tx.send(Message::Progress(Progress::Bytes(3, 7, 1.0)))
                .unwrap();
            if action != CONTINUE {
                app.stop(action);
                tx.send(Message::Finish(if success {
                    Ok(())
                } else {
                    Err("Stopped".into())
                }))
                .unwrap();
            }
            drop(tx);
            app.poll();
            assert!(app.active.is_none() && !app.running);
            assert!(app.queue[0].state == expected);
            assert_eq!(app.queue[0].done, if success { 7 } else { 3 });
        }
    }
}

#[cfg(test)]
#[test]
fn restores_queue_without_restart_and_checks_source_identity() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("movie.mp4");
    std::fs::write(&path, b"example").unwrap();
    let mut app = Transfers {
        usb: true,
        ..Transfers::default()
    };
    app.add(path.clone());
    app.queue[0].state = State::Running;
    app.queue[0].done = 3;
    let mut restored = Transfers::restore(&serde_json::to_vec(&app.queue).unwrap()).unwrap();
    assert!(!restored.running && restored.active.is_none() && !restored.reveal);
    let item = &restored.queue[0];
    assert!(item.state == State::Paused && item.usb && item.done == 3);
    assert_eq!(item.name(false), "Restricted video");
    std::fs::remove_file(path).unwrap();
    restored.queue[0].state = State::Queued;
    restored.begin();
    assert!(restored.queue[0].state == State::Failed);
    assert!(Transfers::restore(b"invalid json").is_err());
}
