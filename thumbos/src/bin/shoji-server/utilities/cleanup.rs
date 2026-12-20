use super::*;
use serde_json::json;
use thumbos::{
    maintenance::{Entry, Page},
    player,
};
pub(super) struct Cleanup {
    volume: &'static str,
    offset: usize,
    page: Page,
    job: Work<Page>,
    status: String,
    review: Option<Entry>,
    target: String,
    remove: bool,
    initial: bool,
}
impl Default for Cleanup {
    fn default() -> Self {
        Self {
            volume: "flash",
            offset: 0,
            page: Page::default(),
            job: Work(None),
            status: "Reading inactive files…".into(),
            review: None,
            target: String::new(),
            remove: false,
            initial: true,
        }
    }
}
impl Cleanup {
    fn request(&mut self, ctx: &Context, change: Option<serde_json::Value>) {
        let volume = self.volume;
        let offset = self.offset;
        self.status = "Checking Chonkster…".into();
        self.job.run(ctx, move || {
            let client = player::client(player::file_address()?)?;
            let post = |payload: serde_json::Value| -> Result<Page> {
                let r = client
                    .post(format!("{}/maintenance", player::BASE))
                    .bearer_auth(player::setting("owner.token")?)
                    .header("X-ThumbOS", "1")
                    .timeout(Duration::from_secs(18))
                    .json(&payload)
                    .send()?;
                if !r.status().is_success() {
                    let msg = r
                        .json::<serde_json::Value>()
                        .ok()
                        .and_then(|j| j["error"].as_str().map(str::to_owned))
                        .unwrap_or_else(|| "Cleanup access refused".into());
                    return Err(msg.into());
                }
                Ok(r.json()?)
            };
            if let Some(cmd) = change {
                post(cmd)?;
            }
            post(json!({"volume":volume,"action":"list","offset":offset}))
        })
    }
    fn content(&mut self, ui: &mut Ui) {
        let idle = !self.job.busy();
        ui.horizontal(|ui| {
            for (name, v) in [("Flash", "flash"), ("SD card", "sd")] {
                if button(ui, name, idle && v != self.volume).clicked() {
                    self.volume = v;
                    self.offset = 0;
                    self.page = Page::default();
                    self.request(ui.ctx(), None)
                }
            }
            if button(ui, "Refresh", idle).clicked() {
                self.request(ui.ctx(), None)
            }
            if button(ui, "Previous", idle && self.offset > 0).clicked() {
                self.offset = self.offset.saturating_sub(24);
                self.request(ui.ctx(), None)
            }
            if button(ui, "Next", idle && self.page.more).clicked() {
                self.offset += 24;
                self.request(ui.ctx(), None)
            }
            ui.label(format!("Page {}", self.offset / 24 + 1));
        });
        section(
            ui,
            format!(
                "{}    ·    Interrupted uploads and note revisions",
                self.volume.to_uppercase()
            ),
        );
        ui.label("Review one item at a time. Removing a partial upload loses its resume point.");
        paper(ui, |ui| {
            if self.page.items.is_empty() && idle {
                ui.label("No items on this page.");
            }
            for item in &self.page.items {
                let kind = if item.revision {
                    "Note revision"
                } else {
                    "Partial upload"
                };
                if row(
                    ui,
                    &item.label,
                    &format!("{kind}   ·   {} bytes   ·   Review…", item.bytes),
                    false,
                    NAVY,
                    Some("file"),
                )
                .clicked()
                    && idle
                {
                    self.review = Some(item.clone());
                    self.remove = false;
                    self.target.clear();
                }
            }
        });
    }
}
impl eframe::App for Cleanup {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.initial {
            self.initial = false;
            self.request(ctx, None)
        }
        if let Some(r) = self.job.poll(ctx) {
            match r {
                Ok(page) => {
                    self.page = page;
                    self.status = format!("Items on this page · {}", self.page.items.len())
                }
                Err(e) => {
                    self.status = e.to_string();
                    self.page = Page::default();
                }
            }
        }
        console(
            ctx,
            "Storage Cleanup    •    Chonkster",
            &self.status.clone(),
            |ui| self.content(ui),
        );
        if let Some(item) = self.review.clone() {
            egui::Modal::new(Id::new("cleanup-review")).show(ctx, |ui| {
                ui.set_width(430.);
                ui.heading(&item.label);
                ui.label(format!("{} bytes on {}", item.bytes, self.volume));
                if item.revision {
                    ui.label("Restore to a new name at the drive root");
                    ui.text_edit_singleline(&mut self.target);
                    let valid = thumbos::storage::valid(&self.target).is_ok();
                    if button(ui, "Restore", !self.remove && valid).clicked() {
                        self.review = None;
                        self.offset = 0;
                        self.request(ctx, Some(json!({
                            "action":"restore", "volume":self.volume, "id":item.id, "to":self.target
                        })));
                    }
                }
                ui.separator();
                ui.checkbox(&mut self.remove, "Permanently delete this item");
                ui.horizontal(|ui| {
                    if button(ui, "Cancel", true).clicked() {
                        self.review = None;
                    }
                    if button(ui, "Delete permanently", self.remove).clicked() {
                        self.review = None;
                        self.offset = 0;
                        self.request(
                            ctx,
                            Some(json!({
                                "action":"purge", "volume":self.volume, "id":item.id, "confirm":true
                            })),
                        );
                    }
                });
            });
        }
    }
}
