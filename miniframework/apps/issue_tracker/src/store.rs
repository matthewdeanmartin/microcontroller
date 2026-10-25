//! Durable issues in a directory: a snapshot plus an append-only journal.
//!
//! - Every change appends the whole changed issue as one record:
//!   length (u32 LE), CRC-32 (u32 LE), protobuf [`Issue`]. Replaying the
//!   journal over the snapshot gives the current issues (last write wins).
//! - A power cut can leave a torn last record. Loading stops at the first
//!   record whose length or checksum is wrong, and cuts the file there, so
//!   at most the change being written is lost.
//! - Past [`COMPACT_BYTES`] of journal, all issues go into a new snapshot
//!   (written beside the old one, then renamed over it), and the journal is
//!   emptied.
//! - The directory is plain `std::fs`: the desktop's disk, or the SD card
//!   mounted through ESP-IDF's VFS on a board.
use crate::messages::{Issue, Snapshot};
use miniframework::wire::{self, Format};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const COMPACT_BYTES: u64 = 256 * 1024;
/// A record larger than this is damage, not an issue.
const MAX_RECORD: usize = 1024 * 1024;

pub struct Store {
    dir: PathBuf,
    journal: File,
    journal_bytes: u64,
}

/// What [`Store::open`] found.
pub struct Loaded {
    pub issues: BTreeMap<u32, Issue>,
    pub next_id: u32,
    /// Bytes cut from a torn journal tail.
    pub cut: u64,
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<(Store, Loaded)> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let mut issues = BTreeMap::new();
        let mut next_id = 1;
        // A crash inside `replace` can leave only the new snapshot's tmp
        // file; the journal was not yet emptied, so replaying it is safe.
        let snapshot =
            fs::read(dir.join("snapshot.pb")).or_else(|_| fs::read(dir.join("snapshot.tmp")));
        if let Ok(bytes) = snapshot {
            let snap: Snapshot = wire::decode(Format::Protobuf, &bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
            next_id = snap.next_id.max(1);
            issues.extend(snap.issues.into_iter().map(|i| (i.id, i)));
        }
        let path = dir.join("journal.log");
        let mut bytes = Vec::new();
        if let Ok(mut f) = File::open(&path) {
            f.read_to_end(&mut bytes)?;
        }
        let mut at = 0;
        while let Some((issue, len)) = record(&bytes[at..]) {
            next_id = next_id.max(issue.id + 1);
            issues.insert(issue.id, issue);
            at += len;
        }
        let cut = (bytes.len() - at) as u64;
        // Not append mode: truncating an append-mode file is refused on
        // Windows and FAT. Every write seeks to the end instead.
        let journal = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)?;
        if cut > 0 {
            journal.set_len(at as u64)?;
            log::warn!("journal: cut {cut} bytes of a torn last record");
        }
        let store = Store {
            dir,
            journal,
            journal_bytes: at as u64,
        };
        Ok((
            store,
            Loaded {
                issues,
                next_id,
                cut,
            },
        ))
    }

    /// Makes `issue` durable before the caller answers.
    pub fn append(&mut self, issue: &Issue) -> io::Result<()> {
        let body =
            wire::to_vec(Format::Protobuf, issue).map_err(|e| io::Error::other(e.to_string()))?;
        let mut rec = Vec::with_capacity(body.len() + 8);
        rec.extend((body.len() as u32).to_le_bytes());
        rec.extend(crc32fast::hash(&body).to_le_bytes());
        rec.extend(&body);
        self.journal.seek(SeekFrom::End(0))?;
        self.journal.write_all(&rec)?;
        self.journal.sync_data()?;
        self.journal_bytes += rec.len() as u64;
        Ok(())
    }

    pub fn needs_compaction(&self) -> bool {
        self.journal_bytes > COMPACT_BYTES
    }

    pub fn journal_bytes(&self) -> u64 {
        self.journal_bytes
    }

    pub fn compact(&mut self, issues: &BTreeMap<u32, Issue>, next_id: u32) -> io::Result<()> {
        let snap = Snapshot {
            issues: issues.values().cloned().collect(),
            next_id,
        };
        let bytes =
            wire::to_vec(Format::Protobuf, &snap).map_err(|e| io::Error::other(e.to_string()))?;
        let tmp = self.dir.join("snapshot.tmp");
        {
            let mut f = File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        replace(&tmp, &self.dir.join("snapshot.pb"))?;
        self.journal.set_len(0)?;
        self.journal.sync_all()?;
        self.journal_bytes = 0;
        Ok(())
    }
}

/// `rename` over an existing file can fail on FAT (the SD card); remove the
/// old one first. A crash between the two leaves only the tmp file, which
/// [`Store::open`] reads, and the journal, which is emptied only after this
/// returns.
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            let _ = fs::remove_file(to);
            fs::rename(from, to)
        }
    }
}

fn record(bytes: &[u8]) -> Option<(Issue, usize)> {
    let len = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let crc = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    if len > MAX_RECORD {
        return None;
    }
    let body = bytes.get(8..8 + len)?;
    if crc32fast::hash(body) != crc {
        return None;
    }
    let issue = wire::decode(Format::Protobuf, body).ok()?;
    Some((issue, 8 + len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("issue_tracker_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn issue(id: u32, title: &str) -> Issue {
        Issue {
            id,
            title: title.into(),
            state: "open".into(),
            ..Default::default()
        }
    }

    #[test]
    fn replay_keeps_the_last_write_and_cuts_a_torn_tail() {
        let d = dir("replay");
        {
            let (mut s, loaded) = Store::open(&d).unwrap();
            assert!(loaded.issues.is_empty());
            s.append(&issue(1, "first")).unwrap();
            s.append(&issue(2, "second")).unwrap();
            s.append(&issue(1, "first, edited")).unwrap();
        }
        // A power cut halfway through the next record.
        let mut f = OpenOptions::new()
            .append(true)
            .open(d.join("journal.log"))
            .unwrap();
        f.write_all(&[40, 0, 0, 0, 1, 2]).unwrap();
        drop(f);
        let (mut s, loaded) = Store::open(&d).unwrap();
        assert_eq!(loaded.cut, 6);
        assert_eq!(loaded.issues[&1].title, "first, edited");
        assert_eq!(loaded.next_id, 3);
        s.append(&issue(3, "after the cut")).unwrap();
        drop(s);
        let (_, loaded) = Store::open(&d).unwrap();
        assert_eq!(loaded.issues.len(), 3, "a write after the cut is readable");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn compaction_moves_everything_into_the_snapshot() {
        let d = dir("compact");
        let (mut s, _) = Store::open(&d).unwrap();
        let mut all = BTreeMap::new();
        for id in 1..=3 {
            let i = issue(id, "x");
            s.append(&i).unwrap();
            all.insert(id, i);
        }
        s.compact(&all, 4).unwrap();
        assert_eq!(s.journal_bytes(), 0);
        s.append(&issue(2, "changed after")).unwrap();
        drop(s);
        let (_, loaded) = Store::open(&d).unwrap();
        assert_eq!(loaded.issues.len(), 3);
        assert_eq!(loaded.issues[&2].title, "changed after");
        assert_eq!(loaded.next_id, 4);
        let _ = fs::remove_dir_all(&d);
    }
}
