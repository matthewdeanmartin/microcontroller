//! One request advances one bounded block. The source never leaves the P4.
use crate::storage::{Shared, StagedFile, child, fail, vacant};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Result, Write},
    path::PathBuf,
    sync::Arc,
};

struct Reservation(Shared);
impl Reservation {
    fn take(drive: &Shared, write: bool) -> Result<Self> {
        let mut d = drive.lock().unwrap();
        d.idle()?;
        if write {
            d.writable()?;
        }
        d.active += 1;
        d.copying = true;
        Ok(Self(drive.clone()))
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        let mut d = self.0.lock().unwrap();
        d.copying = false;
        d.active -= 1;
    }
}

pub struct Copy {
    reader: File,
    staged: StagedFile,
    target: PathBuf,
    size: u64,
    pos: u64,
    digest: Sha256,
    expected: Option<[u8; 32]>,
    // Close files before releasing either drive.
    _source: Reservation,
    _destination: Reservation,
}
impl Copy {
    pub fn begin(
        source: &Shared,
        parts: &[String],
        name: &str,
        destination: &Shared,
    ) -> Result<Self> {
        if Arc::ptr_eq(source, destination) {
            return fail("Select the other volume.");
        }
        let source = Reservation::take(source, false)?;
        let dest = Reservation::take(destination, true)?;
        let path = child(&source.0.lock().unwrap().path(false, parts)?, name)?;
        if !path.is_file() {
            return fail("Only files can be copied between drives.");
        }
        let reader = File::open(path)?;
        let size = reader.metadata()?.len();
        let (target, staged) = {
            let d = dest.0.lock().unwrap();
            let target = vacant(&d.path(false, &[])?, name)?;
            if !crate::storage::room(d.disk()?.free, size, 65536) {
                return fail(
                    "Insufficient destination space. Allow 64 KiB for filesystem overhead.",
                );
            }
            (target, d.temp()?)
        };
        Ok(Self {
            reader,
            staged,
            target,
            size,
            pos: 0,
            digest: Sha256::new(),
            expected: None,
            _source: source,
            _destination: dest,
        })
    }
    // Offsets count both passes. Publication consumes the job.
    pub fn advance(mut self) -> Result<Option<(Self, u64)>> {
        let mut bytes = vec![0; (self.size - self.pos).min(16384) as usize];
        self.reader.read_exact(&mut bytes)?;
        if self.expected.is_none() {
            self.staged.write_all(&bytes)?;
        }
        self.digest.update(&bytes);
        self.pos += bytes.len() as u64;
        if self.pos == self.size {
            if self.reader.read(&mut [0])? != 0 {
                return fail("File size changed during copy.");
            }
            let hash: [u8; 32] = self.digest.finalize_reset().into();
            if let Some(expected) = self.expected {
                if hash != expected {
                    return fail("Copy verification failed. Source retained.");
                }
                drop(self.reader);
                self.staged.persist_noclobber(self.target)?;
                return Ok(None);
            }
            self.staged.as_file().sync_all()?;
            #[cfg(target_os = "espidf")]
            {
                self.reader = self.staged.reopen_read_only()?;
            }
            #[cfg(not(target_os = "espidf"))]
            {
                self.reader = self.staged.reopen()?;
            }
            self.expected = Some(hash);
            self.pos = 0;
        }
        let progress = self.pos
            + if self.expected.is_some() {
                self.size
            } else {
                0
            };
        Ok(Some((self, progress)))
    }
}
