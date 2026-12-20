//! Accessories share one device picker, bounded work queue and shell.
use super::*;
use admin::*;
use serde_json::{Value, json};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use thumbos::{
    desk::Board,
    sdk::{Capability, Device},
    transport::Result,
};
#[path = "instruments/files.rs"]
mod files;
#[path = "instruments/meters.rs"]
mod meters;
pub(super) const TOOLS: [(&str, &str); 10] = [
    ("Disk Map", "--map"),
    ("File Finder", "--find"),
    ("Photo Album", "--album"),
    ("Signal Meter", "--signal"),
    ("Network Neighborhood", "--neighborhood"),
    ("Board Clock", "--clock"),
    ("Thermograph", "--thermograph"),
    ("Power Monitor", "--power"),
    ("Disk Doctor", "--doctor"),
    ("Stopwatch & Alarm", "--timer"),
];
pub(super) fn decode(data: &[u8]) -> Result<ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode()?;
    let image = if image.width() > 1600 || image.height() > 1200 {
        image.thumbnail(1600, 1200)
    } else {
        image
    };
    let size = [image.width() as usize, image.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(
        size,
        &image.into_rgba8(),
    ))
}
enum Data {
    Listing(files::Listing),
    Picture(String, ColorImage),
    Report(String),
    Telemetry(String, Value),
    Timer(Value),
}
#[derive(Default)]
struct Work {
    job: Option<Receiver<Result<Data>>>,
    stop: Arc<AtomicBool>,
    status: String,
    preview: bool,
}
impl Work {
    fn busy(&self) -> bool {
        self.job.is_some()
    }
    fn run(&mut self, msg: &str, f: impl FnOnce(Arc<AtomicBool>) -> Result<Data> + Send + 'static) {
        if self.preview {
            self.status = "Offline sample. No request sent.".into();
            return;
        }
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.status = msg.into();
        self.stop = Default::default();
        let stop = self.stop.clone();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(f(stop));
        });
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct Tool {
    flag: String,
    title: &'static str,
    work: Work,
    files: files::Files,
    meters: meters::Meters,
}
pub(super) fn create(ctx: &Context, flag: &str) -> Box<dyn eframe::App> {
    let preview = fusuma::preview();
    let mut app = Tool {
        flag: flag.into(),
        title: TOOLS.iter().find(|(_, f)| *f == flag).unwrap().0,
        work: Work {
            preview,
            status: if preview {
                "Offline sample • no board requests".into()
            } else {
                "Ready".into()
            },
            job: None,
            stop: Default::default(),
        },
        files: Default::default(),
        meters: Default::default(),
    };
    if preview {
        app.files.sample(ctx);
    }
    Box::new(app)
}
impl eframe::App for Tool {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.work.job {
            let res = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("Worker stopped.".into())),
            };
            if let Some(res) = res {
                self.work.job = None;
                match res {
                    Ok(Data::Listing(list)) => self.files.accept(list, &mut self.work),
                    Ok(Data::Picture(path, image)) => {
                        self.files.picture(ctx, path, image, &mut self.work)
                    }
                    Ok(Data::Report(msg)) => self.files.report(msg, &mut self.work),
                    Ok(Data::Telemetry(id, v)) => self.meters.accept(&id, v, &mut self.work),
                    Ok(Data::Timer(v)) => self.meters.timer(v, &mut self.work),
                    Err(e) => {
                        self.work.status = e.to_string();
                        self.files.failed();
                        self.meters.failed();
                    }
                }
            }
        }
        let status = self.work.status.clone();
        console(ctx, self.title, &status, |ui| {
            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(155, 194, 231);
            if matches!(
                self.flag.as_str(),
                "--map" | "--find" | "--album" | "--doctor"
            ) {
                self.files.ui(ui, &self.flag, &mut self.work);
            } else {
                self.meters.ui(ui, &self.flag, &mut self.work);
            }
        });
        if self.work.busy() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}
fn click(ui: &mut Ui, text: &str) -> bool {
    button(ui, text, true).clicked()
}
