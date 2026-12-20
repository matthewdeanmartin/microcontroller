//! One simulated SSD. All external names are individual path components.
#[cfg(target_os = "espidf")]
pub use crate::flash::StagedFile;
use crate::protocol::{Disk, Row};
use std::{
    fs,
    io::{self, Error, Result},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
};
#[cfg(not(target_os = "espidf"))]
pub use tempfile::NamedTempFile as StagedFile;

pub fn fail<T>(msg: &str) -> Result<T> {
    Err(Error::other(msg.to_owned()))
}

/// Require room for allocation and directory metadata without overflowing.
pub fn room(free: u64, size: u64, reserve: u64) -> bool {
    free.checked_sub(reserve)
        .is_some_and(|remaining| remaining >= size)
}

pub fn valid(s: &str) -> Result<()> {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if s.is_empty()
        || s.encode_utf16().count() > 240
        || s.ends_with(['.', ' '])
        || s.chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        || matches!(
            stem.as_str(),
            "CON" | "AUX" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        })
    {
        return fail("Use a single valid Windows file name.");
    }
    Ok(())
}

fn inspect(path: &Path) -> Result<fs::Metadata> {
    #[cfg(not(target_os = "espidf"))]
    let m = fs::symlink_metadata(path)?;
    #[cfg(target_os = "espidf")]
    let m = fs::metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return fail("Reparse points are outside this drive.");
        }
    }
    if m.is_symlink() || !(m.is_file() || m.is_dir()) {
        return fail("Links and special files are unsupported.");
    }
    Ok(m)
}

fn folder(path: &Path) -> Result<()> {
    if !inspect(path)?.is_dir() {
        return fail("Expected a folder.");
    }
    Ok(())
}

pub fn child(parent: &Path, name: &str) -> Result<PathBuf> {
    valid(name)?;
    let path = parent.join(name);
    inspect(&path)?;
    Ok(path)
}

pub fn vacant(parent: &Path, name: &str) -> Result<PathBuf> {
    valid(name)?;
    let path = parent.join(name);
    #[cfg(not(target_os = "espidf"))]
    let metadata = fs::symlink_metadata(&path);
    #[cfg(target_os = "espidf")]
    let metadata = fs::metadata(&path);
    match metadata {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(e),
        Ok(_) => fail("That name already exists. Choose another name."),
    }
}

#[derive(Default)]
struct Report {
    running: bool,
    text: String,
}

pub struct Drive {
    root: PathBuf,
    pub mounted: bool,
    pub read_only: bool,
    pub active: usize,
    pub media: usize,
    pub copying: bool,
    report: Arc<Mutex<Report>>,
}
pub type Shared = Arc<Mutex<Drive>>;

impl Drive {
    pub fn create(root: &Path) -> Result<Shared> {
        #[cfg(not(target_os = "espidf"))]
        let root = {
            fs::create_dir_all(root)?;
            folder(root)?;
            root.canonicalize()?
        };
        #[cfg(target_os = "espidf")]
        let root = root.to_owned();
        for name in ["Files", "Trash", "Staging"] {
            let dir = root.join(name);
            if !dir.try_exists()? {
                fs::create_dir(&dir)?;
            }
            folder(&dir)?;
        }
        Ok(Arc::new(Mutex::new(Self {
            root,
            mounted: true,
            read_only: false,
            active: 0,
            media: 0,
            copying: false,
            report: Default::default(),
        })))
    }
    pub fn path(&self, trash: bool, parts: &[String]) -> Result<PathBuf> {
        if !self.mounted {
            return fail("Mount the volume first.");
        }
        let mut p = self.root.join(if trash { "Trash" } else { "Files" });
        folder(&p)?;
        for part in parts {
            valid(part)?;
            p.push(part);
            folder(&p)?;
        }
        Ok(p)
    }
    pub fn temp(&self) -> Result<StagedFile> {
        let p = self.root.join("Staging");
        folder(&p)?;
        StagedFile::new_in(p)
    }
    pub fn disk(&self) -> Result<Disk> {
        let r = self.report.lock().unwrap();
        #[cfg(not(target_os = "espidf"))]
        let (capacity, free) = (
            fs2::total_space(&self.root)?,
            fs2::available_space(&self.root)?,
        );
        #[cfg(target_os = "espidf")]
        let (capacity, free) = if self.mounted {
            crate::flash::space(&self.root)?
        } else {
            (0, 0)
        };
        Ok(Disk {
            sd: cfg!(target_os = "espidf") && self.root.starts_with("/sd"),
            on_device: cfg!(target_os = "espidf"),
            mounted: self.mounted,
            read_only: self.read_only,
            capacity,
            free,
            scan: r.text.clone(),
            scanning: r.running,
        })
    }
    /// The private library is a sibling of Files, Trash and Staging.
    /// Only migrate the original video-only Media directory on first use.
    pub fn prepare_library(&self) -> Result<()> {
        let public = self.media_paths(false).0;
        let restricted = self.media_paths(true).0;
        if !restricted.try_exists()? {
            if public.try_exists()? {
                folder(&public)?;
                for entry in fs::read_dir(&public)? {
                    let entry = entry?;
                    if !inspect(&entry.path())?.is_file()
                        || entry
                            .file_name()
                            .to_str()
                            .and_then(crate::media::mime)
                            .is_none()
                    {
                        return fail("Review mixed legacy Media folder before migration.");
                    }
                }
                fs::rename(public, &restricted)?;
            } else {
                fs::create_dir(&restricted)?;
            }
        }
        folder(&restricted)
    }
    pub fn media_paths(&self, restricted: bool) -> (PathBuf, PathBuf) {
        (
            if restricted {
                self.root.join("Restricted")
            } else {
                self.root.join("Files").join("Media")
            },
            self.root.join("Staging"),
        )
    }
    pub fn writable(&self) -> Result<()> {
        if self.copying {
            return fail("Drive busy copying between volumes.");
        }
        if self.media > 0 {
            return fail("SD card is streaming. Finish playback or sync first.");
        }
        if !self.mounted {
            return fail("Mount the volume first.");
        }
        if self.read_only {
            return fail("The volume is write protected.");
        }
        Ok(())
    }
    pub fn idle(&self) -> Result<()> {
        if self.active > 0 || self.report.lock().unwrap().running {
            return fail("Drive busy. Finish transfers and scans first.");
        }
        Ok(())
    }
    pub fn scan(&self) -> Result<()> {
        self.idle()?;
        let roots = vec![self.path(false, &[])?, self.path(true, &[])?];
        let report = self.report.clone();
        *report.lock().unwrap() = Report {
            running: true,
            text: "Scanning files and trash…".into(),
        };
        thread::spawn(move || {
            let text = match inventory(roots) {
                Ok((files, dirs, bytes)) => {
                    format!("{files} files • {dirs} folders • {bytes} bytes (incl. trash)")
                }
                Err(e) => format!("Scan stopped: {e}"),
            };
            *report.lock().unwrap() = Report {
                running: false,
                text,
            };
        });
        Ok(())
    }
}

fn inventory(mut stack: Vec<PathBuf>) -> Result<(u64, u64, u64)> {
    let (mut files, mut folders, mut bytes) = (0, 0, 0);
    while let Some(p) = stack.pop() {
        folder(&p)?;
        for entry in fs::read_dir(p)? {
            let path = entry?.path();
            let m = inspect(&path)?;
            if m.is_dir() {
                folders += 1;
                stack.push(path);
            } else {
                files += 1;
                bytes += m.len();
            }
        }
    }
    Ok((files, folders, bytes))
}

pub fn list(dir: &Path, filter: &str) -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    let filter = filter.to_lowercase();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if valid(&name).is_err() || !name.to_lowercase().contains(&filter) {
            continue;
        }
        let Ok(m) = inspect(&entry.path()) else {
            continue;
        };
        rows.push(Row {
            revision: String::new(),
            name,
            folder: m.is_dir(),
            bytes: if m.is_dir() { 0 } else { m.len() },
            modified: m
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        });
    }
    rows.sort_by_cached_key(|r| (!r.folder, r.name.to_lowercase()));
    Ok(rows)
}
