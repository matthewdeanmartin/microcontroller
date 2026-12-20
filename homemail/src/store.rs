//! Each delivery is one checksummed record containing every recipient and the original MIME.
use std::{
    fs::{File, OpenOptions},
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
const MAGIC: &[u8; 4] = b"HM01";
const MAX_RECORD: usize = 65536 + 20 * 256 + 512;
struct Journal {
    file: File,
    failed: bool,
    index: Index,
}
pub struct Store {
    journal: Mutex<Journal>,
    stage_path: PathBuf,
    pub(crate) mutation: Mutex<()>,
}

/// One incoming DATA stream per listener. The journal lock also owns its staging path.
pub(crate) struct Stage {
    file: Option<BufWriter<File>>,
    path: PathBuf,
    size: usize,
}
impl Stage {
    pub fn push(&mut self, bytes: &[u8]) -> io::Result<bool> {
        if bytes.len() > crate::message::MAX_MESSAGE - self.size {
            return Ok(false);
        }
        self.file.as_mut().unwrap().write_all(bytes)?;
        self.size += bytes.len();
        Ok(true)
    }
    pub fn body(&mut self) -> io::Result<Vec<u8>> {
        let file = self.file.as_mut().unwrap();
        file.flush()?;
        let file = file.get_mut();
        file.rewind()?;
        let mut bytes = vec![0; self.size];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = std::fs::remove_file(&self.path);
    }
}
pub enum DeliveryError {
    Content(&'static str),
    Storage(io::Error),
}
impl Store {
    pub(crate) fn stage(&self) -> io::Result<Stage> {
        let file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&self.stage_path)?;
        Ok(Stage {
            file: Some(BufWriter::with_capacity(4096, file)),
            path: self.stage_path.clone(),
            size: 0,
        })
    }
    pub fn deliver(
        &self,
        accounts: &crate::accounts::Accounts,
        sender: &str,
        recipients: &[String],
        data: &[u8],
    ) -> Result<(), DeliveryError> {
        let mailboxes = Self::envelope(accounts, sender, recipients, data)?;
        let _guard = self.mutation.lock().unwrap();
        self.append_message(&mailboxes, data, None)
            .map_err(DeliveryError::Storage)
    }
    pub(crate) fn envelope(
        accounts: &crate::accounts::Accounts,
        sender: &str,
        recipients: &[String],
        data: &[u8],
    ) -> Result<Vec<String>, DeliveryError> {
        if recipients.is_empty() || recipients.len() > 16 {
            return Err(DeliveryError::Content("invalid household envelope"));
        }
        let sender = accounts
            .resolve(sender)
            .ok_or(DeliveryError::Content("unknown sender"))?;
        let mut mailboxes = Vec::with_capacity(recipients.len());
        for name in recipients {
            let id = accounts
                .resolve(name)
                .ok_or(DeliveryError::Content("unknown recipient"))?;
            if !mailboxes.contains(&id) {
                mailboxes.push(id)
            }
        }
        crate::message::validate_from(data, |from| {
            accounts.resolve(from).as_ref() == Some(&sender)
        })
        .map_err(DeliveryError::Content)?;
        Ok(mailboxes)
    }
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        #[cfg(not(target_os = "espidf"))]
        f.try_lock().map_err(io::Error::other)?;
        let len = f.metadata()?.len();
        let mut index = Index::default();
        let mut offset = 0;
        while offset < len {
            let mut h = [0; 8];
            if len - offset < 8 {
                break;
            }
            f.read_exact(&mut h)?;
            let n = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
            if &h[..4] != MAGIC || !(2..=MAX_RECORD).contains(&n) {
                return Err(io::Error::other("invalid delivery record"));
            }
            if len - offset < 12 + n as u64 {
                break;
            }
            let mut body = vec![0; n];
            f.read_exact(&mut body)?;
            let mut crc = [0; 4];
            f.read_exact(&mut crc)?;
            if crc32fast::hash(&body).to_le_bytes() != crc {
                return Err(io::Error::other("delivery checksum mismatch"));
            }
            let count = u16::from_le_bytes(body[..2].try_into().unwrap()) as usize;
            if count > n - 2 {
                return Err(io::Error::other("invalid envelope"));
            }
            let envelope = std::str::from_utf8(&body[2..2 + count]).map_err(io::Error::other)?;
            index.apply(envelope, &body[2 + count..], offset + 10 + count as u64)?;
            offset += 12 + n as u64;
        }
        if offset < len {
            f.set_len(offset)?;
            f.sync_all()?
        }
        f.seek(SeekFrom::End(0))?;
        let stage = path.with_extension("tmp");
        match std::fs::remove_file(&stage) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        Ok(Self {
            journal: Mutex::new(Journal {
                file: f,
                failed: false,
                index,
            }),
            stage_path: stage,
            mutation: Mutex::new(()),
        })
    }
    pub(crate) fn append_message(
        &self,
        keys: &[String],
        body: &[u8],
        date: Option<i64>,
    ) -> io::Result<()> {
        let mut envelope = keys.to_vec();
        let timestamp = date
            .or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs() as i64)
            })
            .unwrap_or(0);
        envelope.push(format!("@time={timestamp}"));
        self.commit(&envelope, body)
    }
    pub(crate) fn commit(&self, recipients: &[String], body: &[u8]) -> io::Result<()> {
        let envelope = recipients.join("\n");
        let fields = [
            &(envelope.len() as u16).to_le_bytes()[..],
            envelope.as_bytes(),
            body,
        ];
        let size: usize = fields.iter().map(|s| s.len()).sum();
        if size > MAX_RECORD {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut guard = self.journal.lock().unwrap();
        if guard.failed {
            return Err(io::Error::other("mail volume requires recovery"));
        }
        let result = (|| {
            let f = &mut guard.file;
            let start = f.seek(SeekFrom::End(0))?;
            f.write_all(MAGIC)?;
            f.write_all(&(size as u32).to_le_bytes())?;
            let mut crc = crc32fast::Hasher::new();
            for field in fields {
                crc.update(field);
                f.write_all(field)?
            }
            f.write_all(&crc.finalize().to_le_bytes())?;
            f.sync_all()?;
            guard
                .index
                .apply(&envelope, body, start + 10 + envelope.len() as u64)
        })();
        if result.is_err() {
            guard.failed = true
        }
        result
    }
}
#[derive(Clone)]
pub(crate) struct Entry {
    pub uid: u32,
    pub size: usize,
    pop_octets: usize,
    pub flags: u8,
    pub keywords: Vec<String>,
    offset: u64,
    pub received: i64,
    pub removed: bool,
    pub changed: u64,
}

impl Store {
    pub(crate) fn next_uid(&self, key: &str) -> io::Result<u32> {
        let j = self.journal.lock().unwrap();
        u32::try_from(j.index.boxes.get(key).map_or(1, |b| b.rows.len() + 1))
            .map_err(io::Error::other)
    }
    pub(crate) fn snapshot(&self, key: &str) -> io::Result<Mailbox> {
        let guard = self.journal.lock().unwrap();
        if guard.failed {
            return Err(io::Error::other("mail volume requires recovery"));
        }
        Ok(guard.index.boxes.get(key).cloned().unwrap_or_default())
    }
    pub(crate) fn contents(&self, entry: &Entry) -> io::Result<Vec<u8>> {
        self.prefix(entry, entry.size)
    }
    pub(crate) fn prefix(&self, entry: &Entry, limit: usize) -> io::Result<Vec<u8>> {
        self.read_at(entry.offset, entry.size.min(limit))
    }
    pub(crate) fn maildrop(&self, owner: &str) -> io::Result<Vec<crate::pop3::Message>> {
        let j = self.journal.lock().unwrap();
        if j.failed {
            return Err(io::Error::other("mail volume requires recovery"));
        }
        Ok(j.index
            .boxes
            .get(owner)
            .into_iter()
            .flat_map(Mailbox::live)
            .map(|e| crate::pop3::Message {
                uid: e.uid,
                offset: e.offset,
                size: e.size,
                octets: e.pop_octets,
                deleted: false,
            })
            .collect())
    }
    pub(crate) fn read_at(&self, offset: u64, size: usize) -> io::Result<Vec<u8>> {
        let mut guard = self.journal.lock().unwrap();
        guard.file.seek(SeekFrom::Start(offset))?;
        let mut body = vec![0; size];
        guard.file.read_exact(&mut body)?;
        Ok(body)
    }
    // Persist the operation so concurrent sessions changing different flags compose in journal order.
    pub(crate) fn flags(&self, key: &str, uid: u32, change: FlagChange) -> io::Result<()> {
        let bits = match change {
            FlagChange::Add(mask) => 0x40 | mask,
            FlagChange::Remove(mask) => 0x80 | mask,
        };
        self.commit(&[format!("!{key}:{uid}")], &[bits])
    }
}

pub(crate) enum FlagChange {
    Add(u8),
    Remove(u8),
}

#[path = "index.rs"]
mod index;
pub(crate) use index::*;
