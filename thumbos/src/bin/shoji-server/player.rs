//! Single loopback player per application process. A title selection is a
//! fragment digest, so private filenames never become browser history URLs.
use super::*;
use sha2::{Digest, Sha256};
#[derive(Default)]
pub(super) struct Launcher {
    url: Option<String>,
    pending: Option<Receiver<Result<String, String>>>,
    requested: Option<String>,
}
impl Launcher {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn request(&mut self, title: Option<&str>) {
        self.requested = Some(
            title
                .map(|name| format!("#{:x}", Sha256::digest(name.as_bytes())))
                .unwrap_or_default(),
        );
        if self.url.is_some() || self.busy() {
            return;
        }
        let restricted = title.is_none();
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ =
                tx.send(thumbos::player::launch_library(0, restricted).map_err(|e| e.to_string()));
        });
    }
    pub fn poll(&mut self, ctx: &Context, status: &mut String) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(url)) => self.url = Some(url),
                Ok(Err(e)) => {
                    *status = format!("Media Player unavailable. {e}");
                    self.requested = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    *status = "Connecting to Chonkster over HTTPS…".into();
                    ctx.request_repaint_after(Duration::from_millis(120));
                    return;
                }
                Err(_) => {
                    *status = "Media Player failed to start.".into();
                    self.requested = None;
                }
            }
            self.pending = None;
        }
        if let (Some(url), Some(fragment)) = (&self.url, self.requested.take()) {
            ctx.open_url(OpenUrl::new_tab(format!("{url}{fragment}")));
            *status = "Media Player is open. Keep this window running during playback.".into();
        }
    }
}

pub(super) fn playable(v: &View, name: &str) -> bool {
    v.disk.sd
        && v.disk.mounted
        && !v.trash
        && v.breadcrumbs.len() == 2
        && v.breadcrumbs[1].eq_ignore_ascii_case("Media")
        && thumbos::media::mime(name).is_some()
        && v.rows.iter().any(|row| row.name == name && !row.folder)
}
