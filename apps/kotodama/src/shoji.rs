use crate::queue::{Queue, SOURCES};
use chrono::{Local, Timelike};
use serde_json::{json, Value};
fn submit(label: &str, path: &str, next: &str) -> Value {
    json!({"kind":"submit","method":"POST","label":label,"target":format!("/api/v1/{path}"),"next":format!("?page={next}")})
}
fn link(label: &str, q: &str) -> Value {
    json!({"kind":"link","label":label,"method":"GET","target":format!("?page={q}")})
}
pub fn screen(q: &Queue, paired: bool, page: &str, id: u64) -> Value {
    let mut nav = vec![];
    let mut c = vec![];
    if !paired {
        nav.push(link("Pair", "login"));
        c.push(json!({"kind":"text","label":"Pair this desk","value":"Run make -C kotodama pair on the host. The code lasts three minutes."}));
        c.push(json!({"kind":"password","name":"code","label":"One-time code"}));
        c.push(submit("Pair", "login", "home"));
    } else {
        nav.extend([
            link("Announce", "home"),
            link("History", "history"),
            link("Mixer", "mixer"),
        ]);
        let status = if q.settings.muted {
            "Muted"
        } else if q.settings.quiet(Local::now().hour()) {
            "Quiet hours"
        } else {
            "Ready"
        };
        c.push(json!({"kind":"text","label":q.settings.room,"value":format!("{status} · {}%",q.settings.volume)}));
        match page {
            "history" => {
                for l in &q.history {
                    c.push(json!({"kind":"row","label":l.source,"value":format!("{} · {}",l.status,l.text),"time":l.time,"method":"GET","target":format!("?page=replay&id={}",l.id)}));
                }
            }
            "replay" => {
                if let Some(l) = q.history.iter().find(|l| l.id == id) {
                    c.push(json!({"kind":"text","label":l.voice,"value":l.text}));
                    c.push(json!({"kind":"constant","name":"id","value":id.to_string()}));
                    c.push(submit(
                        "Replay with current quiet hours",
                        "replay",
                        "history",
                    ));
                }
            }
            "mixer" => {
                for (name, label, n) in [
                    ("volume", "Volume 1–100", q.settings.volume),
                    ("from", "Quiet from (0–23)", q.settings.from as i32),
                    ("until", "Until (0–23)", q.settings.until as i32),
                ] {
                    c.push(
                        json!({"kind":"integer","name":name,"label":label,"value":n.to_string()}),
                    );
                }
                for source in SOURCES {
                    c.push(json!({"kind":"choice","name":source,"label":source,"options":q.names,"value":q.settings.voices[source]}));
                }
                c.push(submit("Save", "settings", "mixer"));
                c.push(submit(
                    if q.settings.muted { "Unmute" } else { "Mute" },
                    if q.settings.muted { "unmute" } else { "mute" },
                    "mixer",
                ));
                c.push(submit("Stop queue", "stop", "mixer"));
                c.push(submit("Sign out", "logout", "home"));
            }
            _ => {
                c.push(json!({"kind":"choice","name":"source","label":"Voice profile","options":SOURCES,"value":"Desk"}));
                c.push(json!({"kind":"text_input","name":"text","label":"Announcement"}));
                c.push(submit("Send", "speak", "history"));
                c.push(submit(
                    "Preview even during quiet hours",
                    "preview",
                    "history",
                ));
            }
        }
    }
    json!({"schema":"shoji.ui/1","heading":"Kotodama","account":if paired{"Paired"}else{""},"navigation":nav,"controls":c})
}
