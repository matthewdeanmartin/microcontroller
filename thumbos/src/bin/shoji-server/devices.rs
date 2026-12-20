use super::*;
use admin::*;
use serde::Deserialize;
use serde_json::json;
use thumbos::{pair::ROLES, player, transport::Result};

#[derive(Clone, Deserialize)]
struct Device {
    id: String,
    name: String,
    #[serde(default)]
    role: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    user: String,
}
#[derive(Default, Deserialize)]
struct List {
    devices: Vec<Device>,
    pending: Vec<Device>,
}
enum Job {
    Refresh,
    Approve(Device, &'static str),
    Remove(Device),
    RevokeUser(String),
}
type Pending = Receiver<Result<List>>;
struct Devices {
    list: List,
    status: String,
    next: Instant,
    rx: Option<Pending>,
    review: Option<Device>,
    account: String,
    revoke_all: bool,
    role: &'static str,
}
fn update(job: Job) -> Result<List> {
    let client = player::client(player::file_address()?)?;
    let root = format!("{}/devices", player::BASE);
    let req = match job {
        Job::Refresh => client.get(root),
        Job::Approve(d, role) => client
            .post(format!("{root}/approve"))
            .json(&json!({"id":d.id,"code":d.code,"role":role,"user":d.user})),
        Job::RevokeUser(user) => client
            .post(format!("{root}/revoke-user"))
            .json(&json!({"user":user})),
        Job::Remove(d) => client
            .post(format!("{root}/revoke"))
            .json(&json!({"id":d.id})),
    };
    let res = req
        .bearer_auth(player::setting("owner.token")?)
        .header("X-ThumbOS", "1")
        .timeout(Duration::from_secs(12))
        .send()?
        .error_for_status()?;
    Ok(res.json()?)
}
fn permission(role: &str) -> &str {
    match role {
        "matt" => "matt · Restricted media + SD reader",
        "matt-edit" => "matt · Restricted media + SD editor",
        "viewer" => "Shared media only",
        "sd" => "SD reader",
        "sd-edit" => "SD editor",
        "flash" => "Flash reader",
        "flash-edit" => "Flash editor",
        _ => "Unknown",
    }
}
impl Devices {
    fn start(&mut self, job: Job, ctx: &Context) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(update(job));
            ctx.request_repaint();
        });
    }
    fn content(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if button(ui, "Refresh", self.rx.is_none()).clicked() {
                self.start(Job::Refresh, ui.ctx())
            }
            ui.label("On your phone or laptop open");
            ui.monospace("https://chonkster.local:8443/pair");
        });
        section(ui, "Waiting for approval");
        if self.list.pending.is_empty() {
            ui.label("No requests. New requests expire after five minutes.");
        }
        ScrollArea::vertical()
            .id_salt("waiting")
            .max_height(108.)
            .show(ui, |ui| {
                for d in &self.list.pending {
                    ui.horizontal(|ui| {
                        if button(ui, "Review…", self.rx.is_none()).clicked() {
                            self.role = "viewer";
                            self.account = "guest".into();
                            self.review = Some(d.clone());
                        }
                        ui.monospace(&d.code);
                        ui.label(&d.name);
                    });
                }
            });
        ui.separator();
        section(ui, "Trusted devices");
        paper(ui, |ui| {
            ui.label(RichText::new("This desktop  ·  Owner").strong().color(NAVY));
            ui.label("Approves devices using the local owner credential.");
            for d in &self.list.devices {
                ui.separator();
                ui.horizontal(|ui| {
                    if button(ui, "Revoke…", self.rx.is_none()).clicked() {
                        self.revoke_all = false;
                        self.review = Some(d.clone())
                    }
                    ui.vertical(|ui| {
                        ui.strong(format!("{}  ·  {}", d.user, d.name));
                        ui.label(permission(&d.role));
                    });
                });
            }
        });
    }
}
impl eframe::App for Devices {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.rx
            && let Some(reply) = match rx.try_recv() {
                Ok(reply) => Some(reply),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Device worker stopped".into()))
                }
            }
        {
            self.rx = None;
            self.next = Instant::now() + Duration::from_secs(6);
            match reply {
                Ok(list) => {
                    self.list = list;
                    self.status = format!(
                        "Chonkster   •   {} paired   •   {} waiting",
                        self.list.devices.len(),
                        self.list.pending.len()
                    );
                }
                Err(e) => self.status = match e
                    .downcast_ref::<reqwest::Error>()
                    .and_then(|e| e.status())
                {
                    Some(status) => format!(
                        "Chonkster returned {status}. Check the firmware and owner credential."
                    ),
                    None => {
                        "Unable to reach Trusted Devices. Check Wi-Fi and the local credentials."
                            .into()
                    }
                },
            }
        }
        if self.rx.is_none() && self.review.is_none() && Instant::now() >= self.next {
            self.start(Job::Refresh, ctx);
        }
        console(
            ctx,
            "Trusted Devices    •    Chonkster",
            &self.status.clone(),
            |ui| self.content(ui),
        );
        if let Some(d) = self.review.clone() {
            egui::Modal::new(Id::new("review")).show(ctx, |ui| {
                ui.set_max_width(410.);
                let pending = !d.code.is_empty();
                ui.heading(&d.name);
                if pending {
                    ui.label("Compare this code with the one on your other device. Approve only if you requested it and both codes match.");
                    ui.label(RichText::new(&d.code).size(28.).monospace().color(NAVY));
                    ui.label("Account name   ·   1–32 letters, digits, - or _");
                    ui.text_edit_singleline(&mut self.account);
                    let mut users: Vec<_> = self.list.devices.iter().map(|v| v.user.as_str()).collect();
                    users.extend(["matt", "guest"]);
                    users.sort_unstable();
                    users.dedup();
                    ui.horizontal_wrapped(|ui| {
                        for name in users {
                            if ui.small_button(name).clicked() {
                                self.account = name.into();
                            }
                        }
                    });
                    let matt = self.account.trim().eq_ignore_ascii_case("matt");
                    if !matt && self.role.starts_with("matt") {
                        self.role = "viewer";
                    }
                    ComboBox::from_id_salt("role")
                        .width(345.)
                        .selected_text(permission(self.role))
                        .show_ui(ui, |ui| {
                            for role in ROLES {
                                if !role.starts_with("matt") || matt {
                                    ui.selectable_value(&mut self.role, role, permission(role));
                                }
                            }
                        });
                } else {
                    ui.label(format!("Revoke access for {}? Approval will be required again.",d.user));
                    ui.checkbox(&mut self.revoke_all,"Revoke every browser belonging to this account");
                }
                ui.horizontal_wrapped(|ui| {
                    let name = self.account.trim();
                    let valid = (1..=32).contains(&name.len())
                        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
                    if pending && button(ui, "Codes match · Approve", valid).clicked() {
                        let mut approved = d.clone();
                        approved.user = name.to_ascii_lowercase();
                        self.start(Job::Approve(approved, self.role), ctx);
                        self.review = None;
                    }
                    let caption = if pending { "Decline" } else { "Revoke" };
                    if button(ui, caption, true).clicked() {
                        let job = if !pending && self.revoke_all {
                            Job::RevokeUser(d.user)
                        } else {
                            Job::Remove(d)
                        };
                        self.start(job, ctx);
                        self.review = None;
                    }
                    if button(ui, "Cancel", true).clicked() {
                        self.review = None;
                    }
                });
            });
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}
pub fn launch() -> eframe::Result {
    eframe::run_native(
        "Trusted Devices  —  Shoji",
        manager::options([780., 550.], [650., 430.]),
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(create())
        }),
    )
}
pub(super) fn create() -> Box<dyn eframe::App> {
    Box::new(Devices {
        list: List::default(),
        status: "Connecting to Chonkster…".into(),
        rx: None,
        next: Instant::now(),
        review: None,
        account: "guest".into(),
        revoke_all: false,
        role: "viewer",
    })
}
