use crate::{protocol::*, storage::*};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Result, Write},
    path::PathBuf,
};

enum Transfer {
    Upload {
        file: StagedFile,
        target: PathBuf,
        previous: Option<String>,
        size: u64,
        offset: u64,
        hash: Sha256,
    },
    Download {
        file: File,
        size: u64,
        offset: u64,
    },
}
#[derive(Default)]
struct State {
    parts: Vec<String>,
    trash: bool,
    filter: String,
    page: usize,
    clip: Option<(Vec<String>, String, bool)>,
    transfer: Option<Transfer>,
}

pub struct Session {
    drive: Shared,
    state: State,
    cross: Option<crate::cross::Copy>,
}
impl Session {
    pub fn volume(&self) -> &Shared {
        &self.drive
    }
    pub fn busy(&self) -> bool {
        self.state.transfer.is_some() || self.cross.is_some()
    }
    pub fn new(drive: Shared) -> Self {
        Self {
            drive,
            state: State::default(),
            cross: None,
        }
    }
    pub fn copy_to(&mut self, name: &str, dest: &Shared) -> Reply {
        if self.busy() || self.state.trash {
            return Reply::Error {
                message: "Select a regular file outside Trash and finish active transfers first."
                    .into(),
            };
        }
        match crate::cross::Copy::begin(&self.drive, &self.state.parts, name, dest) {
            Ok(job) => {
                self.cross = Some(job);
                Reply::Ack { offset: 0 }
            }
            Err(err) => Reply::Error {
                message: err.to_string(),
            },
        }
    }
    pub fn handle(&mut self, e: Event) -> Reply {
        if let Some(job) = self.cross.take() {
            if e.op == "copy_step" {
                return match job.advance() {
                    Ok(Some((job, offset))) => {
                        self.cross = Some(job);
                        Reply::Ack { offset }
                    }
                    Ok(None) => self
                        .state
                        .view(
                            &self.drive.lock().unwrap(),
                            "Copy verified (SHA-256). Original retained.",
                        )
                        .unwrap_or_else(|e| Reply::Error {
                            message: e.to_string(),
                        }),
                    Err(e) => Reply::Error {
                        message: e.to_string(),
                    },
                };
            }
            drop(job);
            if e.op != "cancel" {
                return Reply::Error {
                    message: "Unexpected event. Copy cancelled.".into(),
                };
            }
        }
        let mut d = self.drive.lock().unwrap();
        let was = self.state.transfer.is_some();
        let result = self.state.dispatch(&mut d, e);
        if result.is_err() {
            self.state.transfer = None;
        }
        d.active = d.active + usize::from(self.state.transfer.is_some()) - usize::from(was);
        result.unwrap_or_else(|e| Reply::Error {
            message: e.to_string(),
        })
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.state.transfer.is_some() {
            self.state.transfer = None;
            self.drive.lock().unwrap().active -= 1;
        }
    }
}

impl State {
    fn navigate(&mut self) {
        self.filter.clear();
        self.page = 0;
    }
    fn view(&mut self, d: &Drive, status: &str) -> Result<Reply> {
        let disk = d.disk()?;
        let mut status = status.to_owned();
        let mut rows = if d.mounted {
            if d.path(self.trash, &self.parts).is_err() {
                self.parts.clear();
                self.navigate();
                status = "Location changed. Returned to root.".into();
            }
            list(&d.path(self.trash, &self.parts)?, &self.filter)?
        } else {
            vec![]
        };
        let total = rows.len();
        self.page = self.page.min(total.saturating_sub(1) / PAGE);
        rows = rows.into_iter().skip(self.page * PAGE).take(PAGE).collect();
        let mut actions = vec![];
        let mut add = |group: &str, op: &str, label: &str, input: &str, enabled: bool| {
            actions.push(Action {
                op: op.into(),
                label: label.into(),
                input: input.into(),
                group: group.into(),
                enabled,
            })
        };
        let online = d.mounted;
        let live = online && !self.trash;
        let writable = live && !d.read_only;
        add("Folder", "mkdir", "New folder", "name", writable);
        add("Folder", "upload", "Import", "upload", writable);
        add(
            "Folder",
            "paste",
            "Paste",
            "",
            writable && self.clip.is_some(),
        );
        add("Item", "open", "Open", "item", live);
        add("Item", "download", "Export", "file", live);
        add("Item", "rename", "Rename", "rename", writable);
        add("Item", "copy", "Copy", "file", live);
        add("Item", "cut", "Cut", "item", writable);
        if self.trash {
            add(
                "Item",
                "restore",
                "Restore to root",
                "item",
                online && !d.read_only,
            );
        } else {
            add("Item", "trash", "Trash", "confirm", writable);
        }
        add("Drive", "scan", "Scan usage", "", online && !disk.scanning);
        add(
            "Drive",
            "protect",
            if d.read_only {
                "Allow writes"
            } else {
                "Write protect"
            },
            "",
            online,
        );
        if online {
            add("Drive", "eject", "Eject SSD", "", true);
        } else {
            add("Drive", "mount", "Mount SSD", "", true);
        }
        let mut breadcrumbs = vec![if self.trash {
            "Trash".into()
        } else {
            "SSD".into()
        }];
        breadcrumbs.extend(self.parts.clone());
        let path = breadcrumbs.join(" / ");
        Ok(Reply::View(Box::new(View {
            version: VERSION,
            title: "File Manager".into(),
            path,
            breadcrumbs,
            rows,
            actions,
            disk,
            page: self.page,
            total,
            filter: self.filter.clone(),
            status,
            trash: self.trash,
            clipboard: self
                .clip
                .as_ref()
                .map(|(_, name, cut)| format!("{}: {name}", if *cut { "Cut" } else { "Copy" }))
                .unwrap_or_default(),
        })))
    }
    fn dispatch(&mut self, d: &mut Drive, e: Event) -> Result<Reply> {
        let op = e.op.as_str();
        let name = e.name.as_str();
        if op == "cancel" {
            self.transfer = None;
            return self.view(d, "Transfer cancelled");
        }
        if self.transfer.is_some() {
            return self.step(d, e);
        }
        match op {
            "hello" | "refresh" => return self.view(d, "Ready"),
            "root" | "bin" => {
                self.trash = op == "bin";
                self.parts.clear();
                self.navigate();
                return self.view(d, "Ready");
            }
            "mount" => {
                d.mounted = true;
                self.parts.clear();
                self.trash = false;
                self.navigate();
                return self.view(d, "SSD mounted");
            }
            "eject" => {
                d.idle()?;
                d.mounted = false;
                return self.view(d, "Virtual SSD ejected");
            }
            _ => {}
        }
        if !d.mounted {
            return fail("The volume is ejected.");
        }
        match op {
            "protect" => {
                d.idle()?;
                d.read_only = match e.value.as_str() {
                    "on" => true,
                    "off" => false,
                    "" => !d.read_only,
                    _ => return fail("Invalid write policy."),
                };
                return self.view(d, "Drive policy updated");
            }
            "scan" => {
                d.scan()?;
                return self.view(d, "Scanning in background");
            }
            "ancestor" => {
                self.parts.truncate(e.size as usize);
                self.navigate();
                return self.view(d, "Ready");
            }
            "search" => {
                if e.value.len() > 256 {
                    return fail("Search is too long.");
                }
                self.page = 0;
                self.filter = e.value;
                return self.view(d, "Filtered by name");
            }
            "prev" => {
                self.page = self.page.saturating_sub(1);
                return self.view(d, "Ready");
            }
            "next" => {
                self.page += 1;
                return self.view(d, "Ready");
            }
            _ => {}
        }
        let dir = d.path(self.trash, &self.parts)?;
        if self.trash {
            if op != "restore" {
                return fail("Restore an item before using it.");
            }
            d.writable()?;
            fs::rename(child(&dir, name)?, vacant(&d.path(false, &[])?, name)?)?;
            return self.view(d, "Restored to volume root");
        }
        match op {
            "open" => {
                let p = child(&dir, name)?;
                if p.is_dir() {
                    self.parts.push(name.into());
                    self.navigate();
                    return self.view(d, "Ready");
                }
                let mut b = Vec::new();
                File::open(p)?.take(8193).read_to_end(&mut b)?;
                let truncated = b.len() > 8192;
                b.truncate(8192);
                let text = match std::str::from_utf8(&b) {
                    Ok(s) if !s.contains('\0') => s.to_owned(),
                    Err(err) if truncated && err.error_len().is_none() => {
                        std::str::from_utf8(&b[..err.valid_up_to()])
                            .unwrap()
                            .to_owned()
                    }
                    _ => return fail("Preview supports UTF-8 text. Export this file to open it."),
                };
                return Ok(Reply::Preview {
                    name: name.into(),
                    text,
                    truncated,
                });
            }
            "download" => {
                let p = child(&dir, name)?;
                if !p.is_file() {
                    return fail("Select a file to export.");
                }
                let file = File::open(p)?;
                let size = file.metadata()?.len();
                self.transfer = Some(Transfer::Download {
                    file,
                    size,
                    offset: 0,
                });
                return Ok(Reply::Ack { offset: size });
            }
            "copy" | "cut" => {
                if op == "cut" {
                    d.writable()?;
                }
                if child(&dir, name)?.is_dir() && op == "copy" {
                    return fail("Only files can be copied.");
                }
                self.clip = Some((self.parts.clone(), name.into(), op == "cut"));
                return self.view(d, "Navigate to the destination and choose Paste");
            }
            _ => {}
        }
        d.writable()?;
        let status = match op {
            "mkdir" => {
                fs::create_dir(vacant(&dir, &e.value)?)?;
                "Folder created"
            }
            "rename" => {
                fs::rename(child(&dir, name)?, vacant(&dir, &e.value)?)?;
                "Renamed"
            }
            "trash" => {
                fs::rename(child(&dir, name)?, vacant(&d.path(true, &[])?, name)?)?;
                "Moved to trash"
            }
            "paste" => {
                let Some((parts, file, cut)) = &self.clip else {
                    return fail("Clipboard is empty.");
                };
                let source = child(&d.path(false, parts)?, file)?;
                let target = vacant(&dir, file)?;
                if *cut {
                    fs::rename(source, target)?;
                } else {
                    let mut temp = d.temp()?;
                    io::copy(&mut File::open(source)?, &mut temp)?;
                    temp.as_file().sync_all()?;
                    temp.persist_noclobber(target)?;
                }
                self.clip = None;
                "Pasted"
            }
            "upload" | "revise" => {
                let (target, previous) = if op == "revise" {
                    if e.size > 65536
                        || e.value.len() != 64
                        || !e.value.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        return fail("Invalid revision or note exceeds 64 KiB.");
                    }
                    let target = child(&dir, name)?;
                    if !target.is_file() || target.metadata()?.len() > 65536 {
                        return fail("Select a text file up to 64 KiB.");
                    }
                    (target, Some(e.value))
                } else {
                    (vacant(&dir, name)?, None)
                };
                if e.size > i32::MAX as u64 {
                    return fail("Upload limit is 2147483647 bytes.");
                }
                if !room(d.disk()?.free, e.size, 65536) {
                    return fail("Not enough volume space. Allow 64 KiB for filesystem overhead.");
                }
                self.transfer = Some(Transfer::Upload {
                    file: d.temp()?,
                    target,
                    previous,
                    size: e.size,
                    offset: 0,
                    hash: Sha256::new(),
                });
                return Ok(Reply::Ack { offset: 0 });
            }
            _ => return fail("Unknown Shoji event."),
        };
        self.view(d, status)
    }

    fn step(&mut self, d: &Drive, e: Event) -> Result<Reply> {
        match self.transfer.as_mut().unwrap() {
            Transfer::Upload {
                file,
                offset,
                size,
                hash,
                ..
            } if e.op == "write" => {
                let b = STANDARD.decode(e.value).map_err(io::Error::other)?;
                if b.is_empty()
                    || b.len() > CHUNK
                    || e.size != *offset
                    || *offset + b.len() as u64 > *size
                {
                    return fail("Invalid upload chunk.");
                }
                file.write_all(&b)?;
                hash.update(&b);
                *offset += b.len() as u64;
                Ok(Reply::Ack { offset: *offset })
            }
            Transfer::Upload { .. } if e.op == "finish" => {
                let Some(Transfer::Upload {
                    file,
                    target,
                    previous,
                    size,
                    offset,
                    hash,
                }) = self.transfer.take()
                else {
                    unreachable!()
                };
                if size != offset
                    || (!e.value.is_empty() && format!("{:x}", hash.finalize()) != e.value)
                {
                    return fail("Upload length or checksum mismatch.");
                }
                file.as_file().sync_all()?;
                if let Some(prior) = previous {
                    d.writable()?;
                    // Compare and replace under the same drive lock. FAT renames require
                    // an empty destination. Retain the original in Trash for recovery.
                    let name = target
                        .file_name()
                        .and_then(|n| n.to_str())
                        .ok_or_else(|| io::Error::other("Invalid name"))?;
                    let current = child(&d.path(false, &self.parts)?, name)?;
                    if current != target
                        || !current.is_file()
                        || current.metadata()?.len() > 65536
                        || format!("{:x}", Sha256::digest(fs::read(&current)?)) != prior
                    {
                        return fail("File changed. Reopen it or use Save As.");
                    }
                    let trash = d.path(true, &[])?;
                    let short: String = name.chars().take(80).collect();
                    let backup = (1..=9999)
                        .map(|i| format!("{short}.{:8.8}-{i}.bak", prior))
                        .find_map(|n| vacant(&trash, &n).ok())
                        .ok_or_else(|| io::Error::other("Cannot back up the old revision"))?;
                    fs::rename(&target, &backup)?;
                    if file.persist_noclobber(target.clone()).is_err() {
                        if target.try_exists()? || fs::rename(backup, &target).is_err() {
                            return fail("Save failed. Recover the prior revision from Trash.");
                        }
                        return fail("Save failed. Original restored.");
                    }
                } else {
                    file.persist_noclobber(target)?;
                }
                Ok(Reply::Ack { offset })
            }
            Transfer::Download { file, size, offset } if e.op == "read" => {
                let mut bytes = vec![0; (*size - *offset).min(CHUNK as u64) as usize];
                file.read_exact(&mut bytes)?;
                *offset += bytes.len() as u64;
                let done = *offset == *size;
                let reply = Reply::Chunk {
                    data: STANDARD.encode(bytes),
                    offset: *offset,
                    done,
                };
                if done {
                    self.transfer = None;
                }
                Ok(reply)
            }
            _ => fail("Unexpected transfer event. Transfer cancelled."),
        }
    }
}
