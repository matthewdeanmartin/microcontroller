use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const STANDARD: [&str; 4] = ["INBOX", "Sent", "Drafts", "Trash"];
pub(crate) fn standard_key(owner: &str, name: &str) -> String {
    if name == "INBOX" {
        owner.into()
    } else {
        format!("{owner}/{name}")
    }
}
#[derive(Clone, Default)]
pub(crate) struct Mailbox {
    pub rows: Vec<Entry>,
    pub version: u64,
}
impl Mailbox {
    pub fn live(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.rows.iter().filter(|e| !e.removed)
    }
    pub fn get(&self, id: u32) -> Option<&Entry> {
        id.checked_sub(1)
            .and_then(|i| self.rows.get(i as usize))
            .filter(|e| !e.removed)
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Folder {
    pub name: String,
    pub key: String,
    pub subscribed: bool,
    pub validity: u32,
}
#[derive(Serialize, Deserialize)]
pub(crate) enum FlagMode {
    Add,
    Remove,
    Replace,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct FlagPatch {
    pub mode: FlagMode,
    pub mask: u8,
    pub tags: Vec<String>,
}
impl FlagPatch {
    pub fn apply(&self, e: &Entry) -> (u8, Vec<String>) {
        match self.mode {
            FlagMode::Replace => (self.mask, self.tags.clone()),
            FlagMode::Add => {
                let mut tags = e.keywords.clone();
                tags.extend(self.tags.iter().cloned());
                tags.sort();
                tags.dedup();
                (e.flags | self.mask, tags)
            }
            FlagMode::Remove => (
                e.flags & !self.mask,
                e.keywords
                    .iter()
                    .filter(|k| !self.tags.contains(k))
                    .cloned()
                    .collect(),
            ),
        }
    }
}
#[derive(Serialize, Deserialize)]
pub(crate) enum Edit {
    FolderList {
        owner: String,
        folders: Vec<Folder>,
    },
    MessageFlags {
        key: String,
        uids: Vec<u32>,
        patch: FlagPatch,
    },
    Transfer {
        from: String,
        to: Option<String>,
        uids: Vec<u32>,
        remove: bool,
    },
}
#[derive(Default)]
pub(super) struct Index {
    pub(super) boxes: BTreeMap<String, Mailbox>,
    folders: BTreeMap<String, Vec<Folder>>,
    receipts: BTreeMap<String, String>,
    revision: u64,
}
impl Index {
    pub(super) fn apply(&mut self, envelope: &str, body: &[u8], offset: u64) -> io::Result<()> {
        self.revision += 1;
        let version = self.revision;
        if envelope == "@edit" {
            match serde_json::from_slice(body).map_err(io::Error::other)? {
                Edit::MessageFlags { key, uids, patch } => {
                    if let Some(b) = self.boxes.get_mut(&key) {
                        for uid in uids {
                            if let Some(e) =
                                uid.checked_sub(1).and_then(|i| b.rows.get_mut(i as usize))
                            {
                                (e.flags, e.keywords) = patch.apply(e);
                                e.changed = version;
                                b.version = version;
                            }
                        }
                    }
                }
                Edit::FolderList { owner, folders } => {
                    self.folders.insert(owner, folders);
                }
                Edit::Transfer {
                    from,
                    to,
                    uids,
                    remove,
                } => {
                    for uid in uids {
                        let entry = self.boxes.get(&from).and_then(|b| b.get(uid)).cloned();
                        if let Some(mut e) = entry {
                            if let Some(key) = &to {
                                let dest = self.boxes.entry(key.clone()).or_default();
                                e.uid =
                                    u32::try_from(dest.rows.len() + 1).map_err(io::Error::other)?;
                                e.changed = version;
                                e.flags &= !16;
                                dest.rows.push(e);
                                dest.version = version;
                            }
                            if remove {
                                self.remove(&from, uid);
                            }
                        }
                    }
                }
            }
            return Ok(());
        }
        if let Some((key, uid)) = envelope.strip_prefix('!').and_then(|s| s.rsplit_once(':')) {
            let uid: u32 = uid.parse().map_err(io::Error::other)?;
            if let Some(b) = self.boxes.get_mut(key) {
                if let Some(e) = uid.checked_sub(1).and_then(|i| b.rows.get_mut(i as usize)) {
                    let bits = *body.first().ok_or(io::ErrorKind::InvalidData)?;
                    e.flags = match bits & 0xc0 {
                        0x40 => e.flags | (bits & 63),
                        0x80 => e.flags & !(bits & 63),
                        0 => bits,
                        _ => return Err(io::ErrorKind::InvalidData.into()),
                    };
                    e.changed = version;
                    b.version = version;
                }
            }
            return Ok(());
        }
        let flags = envelope
            .lines()
            .find_map(|s| s.strip_prefix('#')?.parse().ok())
            .unwrap_or(0);
        // Older deliveries had only a Date header. Preserve that value across replays.
        let received = envelope
            .lines()
            .find_map(|s| s.strip_prefix("@time=")?.parse().ok())
            .unwrap_or_else(|| {
                use mailparse::MailHeaderMap;
                mailparse::parse_headers(body)
                    .ok()
                    .and_then(|(h, _)| h.get_first_value("Date"))
                    .and_then(|s| mailparse::dateparse(&s).ok())
                    .unwrap_or(0)
            });
        for key in envelope.lines() {
            if key.starts_with("@tags=") || key.starts_with("@time=") || key.starts_with("@seen=") {
                continue;
            }

            if key.starts_with('#') {
                continue;
            }
            if let Some((id, digest)) = key.strip_prefix('?').and_then(|s| s.rsplit_once(':')) {
                self.receipts.insert(id.into(), digest.into());
                continue;
            }
            if let Some((key, uid)) = key
                .strip_prefix("~remove:")
                .and_then(|s| s.rsplit_once(':'))
            {
                self.remove(key, uid.parse().map_err(io::Error::other)?);
                continue;
            }
            let b = self.boxes.entry(key.into()).or_default();
            b.rows.push(Entry {
                uid: u32::try_from(b.rows.len() + 1).map_err(io::Error::other)?,
                received,
                keywords: envelope
                    .lines()
                    .find_map(|l| l.strip_prefix("@tags="))
                    .unwrap_or("")
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect(),
                size: body.len(),
                pop_octets: crate::pop3::octets(body),
                offset,
                flags: if envelope
                    .lines()
                    .any(|s| s.strip_prefix("@seen=") == Some(key))
                {
                    flags | 1
                } else {
                    flags
                },
                changed: version,
                removed: false,
            });
            b.version = version;
        }
        Ok(())
    }
    fn remove(&mut self, key: &str, uid: u32) {
        if let Some(b) = self.boxes.get_mut(key) {
            if let Some(e) = uid.checked_sub(1).and_then(|i| b.rows.get_mut(i as usize)) {
                e.removed = true;
                e.changed = self.revision;
                b.version = self.revision;
            }
        }
    }
}
impl Store {
    pub(crate) fn known_accounts(&self) -> Vec<String> {
        self.journal
            .lock()
            .unwrap()
            .index
            .boxes
            .keys()
            .filter_map(|s| s.split('/').next().map(str::to_owned))
            .collect()
    }
    pub(crate) fn folders(&self, owner: &str) -> Vec<Folder> {
        self.journal
            .lock()
            .unwrap()
            .index
            .folders
            .get(owner)
            .cloned()
            .unwrap_or_else(|| {
                STANDARD
                    .iter()
                    .map(|n| Folder {
                        name: n.to_string(),
                        key: standard_key(owner, n),
                        subscribed: true,
                        validity: 1,
                    })
                    .collect()
            })
    }
    pub(crate) fn revision(&self) -> u64 {
        self.journal.lock().unwrap().index.revision
    }
    pub(crate) fn next_generation(&self) -> io::Result<u32> {
        u32::try_from(self.journal.lock().unwrap().index.revision + 2).map_err(io::Error::other)
    }
    pub(crate) fn receipt(&self, id: &str) -> Option<String> {
        self.journal.lock().unwrap().index.receipts.get(id).cloned()
    }
    pub(crate) fn edit(&self, edit: Edit) -> io::Result<()> {
        self.commit(
            &["@edit".into()],
            &serde_json::to_vec(&edit).map_err(io::Error::other)?,
        )
    }
}
