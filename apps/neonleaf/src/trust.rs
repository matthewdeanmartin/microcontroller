//! The browser keeps the random cookie. The store holds miniframework session
//! records only. Keep it separate from snapshots that can roll back on boot.
use miniframework::{
    kv::Kv,
    session::{Record, SessionConfig, Sessions},
    Request,
};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const KEY: &str = "trusted";
const MAX: usize = 6;
pub const LIFETIME: u64 = 365 * 86400;
const WRITE_ERROR: &str = "Could not save device access";
#[derive(Serialize, Deserialize)]
struct Stored {
    hash: [u8; 32],
    slot: u32,
    created: u64,
    name: String,
}

pub struct Trust {
    storage: Box<dyn Kv>,
    sessions: Sessions,
    names: Vec<(u32, String)>,
}
fn config() -> SessionConfig {
    let mut config = SessionConfig::new("leaf");
    config.per_subject = 1;
    config.capacity = MAX;
    config.absolute_secs = LIFETIME;
    config.idle_secs = LIFETIME;
    config.touch_secs = u64::MAX;
    config
}
fn clock() -> Option<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    (now >= 1767225600).then_some(now)
}
impl Trust {
    pub fn open(storage: Box<dyn Kv>) -> Self {
        let rows: Vec<Stored> = storage
            .get(KEY)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut records = vec![];
        let mut names = vec![];
        for row in rows {
            if !(1..=MAX as u32).contains(&row.slot) || names.iter().any(|(n, _)| *n == row.slot) {
                continue;
            }
            records.push(Record {
                subject: row.slot,
                hash: row.hash,
                created: row.created,
                last_seen: row.created,
            });
            names.push((row.slot, row.name));
        }
        Self {
            storage,
            names,
            sessions: Sessions::restore(config(), records),
        }
    }
    pub fn names(&self) -> &[(u32, String)] {
        &self.names
    }
    fn save(&mut self, mut next: Sessions, names: Vec<(u32, String)>) -> Result<(), String> {
        let rows: Vec<_> = next
            .records()
            .iter()
            .map(|r| Stored {
                slot: r.subject,
                hash: r.hash,
                created: r.created,
                name: names
                    .iter()
                    .find(|(n, _)| *n == r.subject)
                    .unwrap()
                    .1
                    .clone(),
            })
            .collect();
        let data = serde_json::to_vec(&rows).map_err(|_| WRITE_ERROR)?;
        self.storage.set(KEY, &data).map_err(|_| WRITE_ERROR)?;
        if self.storage.get(KEY).as_deref() != Some(&data) {
            self.sessions = Sessions::new(config());
            self.names.clear();
            return Err(WRITE_ERROR.into());
        }
        next.saved();
        self.sessions = next;
        self.names = names;
        Ok(())
    }
    pub fn check(&mut self, req: &Request<'_>) -> Option<u32> {
        let id = self.sessions.check(req, clock());
        if self.sessions.dirty() {
            // A session issued before SNTP sync receives its creation date on
            // first use with a clock. Ordinary requests cause no flash writes.
            let names = self
                .names
                .iter()
                .filter(|(n, _)| self.sessions.count(*n) > 0)
                .cloned()
                .collect();
            let next = Sessions::restore(config(), self.sessions.records().to_vec());
            self.save(next, names).ok()?;
        }
        id
    }
    pub fn issue(&mut self, label: &str, replace: Option<u32>) -> Result<String, String> {
        let mut next = Sessions::restore(config(), self.sessions.records().to_vec());
        let now = clock();
        next.prune(now);
        if let Some(slot) = replace {
            next.revoke_subject(slot);
        }
        let mut names: Vec<_> = self
            .names
            .iter()
            .filter(|(n, _)| next.count(*n) > 0)
            .cloned()
            .collect();
        let slot = (1..=MAX as u32)
            .find(|n| next.count(*n) == 0)
            .ok_or("Six devices saved. Forget one on the reader first.")?;
        let name: String = label
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " -_.".contains(*c))
            .take(22)
            .collect();
        names.push((
            slot,
            if name.trim().is_empty() {
                format!("Browser {slot}")
            } else {
                name
            },
        ));
        let token = next
            .create(slot, now)
            .map_err(|_| "Could not create session")?;
        self.save(next, names)?;
        Ok(token)
    }
    pub fn forget(&mut self, slot: Option<u32>) -> Result<(), String> {
        let mut next = Sessions::restore(config(), self.sessions.records().to_vec());
        if let Some(n) = slot {
            next.revoke_subject(n);
        } else {
            next = Sessions::new(config());
        }
        let names = self
            .names
            .iter()
            .filter(|(n, _)| next.count(*n) > 0)
            .cloned()
            .collect();
        self.save(next, names)
    }
}
