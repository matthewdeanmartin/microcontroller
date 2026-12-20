//! Owner-only inspection of inactive media stages and saved Notepad revisions.
//! File names for deletion come from an on-device rescan, never the request.
use crate::storage::{Drive, child, fail, vacant, valid};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufReader, Read, Write},
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    pub revision: bool,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Page {
    pub items: Vec<Entry>,
    pub more: bool,
}
fn hex(s: &str, size: usize) -> bool {
    s.len() == size && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn label(name: &str, revision: bool) -> Option<String> {
    if revision {
        let (base, suffix) = name.strip_suffix(".bak")?.rsplit_once('.')?;
        let (short, n) = suffix.split_once('-')?;
        (hex(short, 8)
            && n.parse::<u16>().is_ok_and(|i| (1..=9999).contains(&i))
            && !base.is_empty())
        .then(|| name.into())
    } else {
        let (scope, digest) = name.strip_suffix(".partial")?.split_once('-')?;
        if !hex(digest, 64) {
            return None;
        }
        let title = match scope {
            "restricted" => "Restricted video",
            "movie" => "Shared video",
            _ => return None,
        };
        Some(format!("{title} · {}…", &digest[..8]))
    }
}
fn run(d: &Drive, volume: &str, req: &Value) -> io::Result<Page> {
    d.idle()?;
    if !d.mounted {
        return fail("Volume offline");
    }
    let action = req["action"].as_str().unwrap_or("");
    let list = action == "list";
    if !list {
        d.writable()?;
    }
    let mut skip = req["offset"].as_u64().unwrap_or(0);
    let mut page = Page::default();
    for revision in [false, true] {
        let folder = if revision {
            d.path(true, &[])?
        } else {
            d.media_paths(false).1
        };
        for entry in fs::read_dir(&folder)? {
            let Ok(name) = entry?.file_name().into_string() else {
                continue;
            };
            let Some(label) = label(&name, revision) else {
                continue;
            };
            let Ok(path) = child(&folder, &name) else {
                continue;
            };
            let info = fs::metadata(&path)?;
            if !info.is_file() {
                continue;
            }
            let bytes = info.len();
            let stamp = info
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .unwrap_or_default()
                .as_nanos();
            let id = format!(
                "{:x}",
                Sha256::digest(format!("{volume}/{revision}/{name}/{bytes}/{stamp}").as_bytes())
            );
            if list {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                if page.items.len() == 24 {
                    page.more = true;
                    return Ok(page);
                }
                page.items.push(Entry {
                    id,
                    label,
                    bytes,
                    revision,
                });
            } else if req["id"] == id {
                match action {
                    "purge" if req["confirm"] == true => fs::remove_file(&path)?,
                    "restore" if revision => {
                        let to = req["to"].as_str().unwrap_or("");
                        valid(to)?;
                        fs::rename(path, vacant(&d.path(false, &[])?, to)?)?;
                    }
                    _ => return fail("Invalid cleanup action"),
                }
                return Ok(Page::default());
            }
        }
    }
    if list {
        Ok(page)
    } else {
        fail("Selection changed. Refresh and try again.")
    }
}

pub fn serve(
    input: &mut BufReader<&mut (impl Read + Write)>,
    raw: &str,
    flash: &crate::storage::Shared,
    sd: &crate::media::Rack,
    owner: &str,
) -> io::Result<()> {
    use crate::media::{headers, valid_key};
    let field = |key: &str| {
        raw.lines()
            .skip(1)
            .filter_map(|s| s.split_once(':'))
            .find(|(n, _)| n.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    if owner.is_empty()
        || !raw.starts_with("POST /maintenance HTTP/1.1\r\n")
        || field("host") != Some("chonkster.local:8443")
        || field("origin").is_some()
        || field("x-thumbos") != Some("1")
        || field("transfer-encoding").is_some()
        || !field("authorization").is_some_and(|v| valid_key(v, &format!("Bearer {owner}")))
    {
        return headers(input.get_mut(), "403 Forbidden", "text/plain", 0, "");
    }
    let Some(len) = field("content-length")
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| *n <= 2048)
    else {
        return headers(input.get_mut(), "400 Bad Request", "text/plain", 0, "");
    };
    let mut body = vec![0; len];
    input.read_exact(&mut body)?;
    let reply = (|| -> io::Result<Page> {
        let req: Value = serde_json::from_slice(&body)?;
        let volume = req["volume"].as_str().unwrap_or("");
        let drive = match volume {
            "flash" => flash.clone(),
            "sd" => sd
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| io::Error::other("SD offline"))?,
            _ => return fail("Unknown volume"),
        };
        run(&drive.lock().unwrap(), volume, &req)
    })();
    let (status, data) = match reply {
        Ok(page) => ("200 OK", serde_json::to_vec(&page)?),
        Err(e) => (
            "409 Conflict",
            serde_json::to_vec(&serde_json::json!({"error":e.to_string()}))?,
        ),
    };
    headers(
        input.get_mut(),
        status,
        "application/json",
        data.len() as u64,
        "",
    )?;
    input.get_mut().write_all(&data)
}

#[cfg(all(test, not(target_os = "espidf")))]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn bounded_selection_revalidates_and_preserves_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let drive = Drive::create(dir.path()).unwrap();
        let mut d = drive.lock().unwrap();
        let stage = dir
            .path()
            .join("Staging")
            .join(format!("restricted-{}.partial", "a".repeat(64)));
        let backup = dir.path().join("Trash/demo.txt.1234abcd-1.bak");
        let doc = dir.path().join("Trash/original.txt");
        for path in [&stage, &backup, &doc] {
            fs::write(path, "abc").unwrap();
        }
        let list = || json!({"action":"list"});
        let rows = run(&d, "sd", &list()).unwrap().items;
        assert_eq!(rows.len(), 2);
        let purge = json!({"action":"purge","confirm":true,"id":rows[0].id});
        d.active = 1;
        assert!(run(&d, "sd", &purge).is_err());
        d.active = 0;
        d.read_only = true;
        assert!(run(&d, "sd", &purge).is_err());
        d.read_only = false;
        fs::write(&stage, "abcde").unwrap();
        assert!(run(&d, "sd", &purge).is_err());
        let fresh = run(&d, "sd", &list()).unwrap().items;
        run(
            &d,
            "sd",
            &json!({"action":"purge","confirm":true,"id":fresh[0].id}),
        )
        .unwrap();
        assert!(!stage.exists());
        let restore = |to: &str| json!({"action":"restore","id":rows[1].id,"to":to});
        assert!(run(&d, "sd", &restore("../file")).is_err());
        run(&d, "sd", &restore("demo.txt")).unwrap();
        assert_eq!(fs::read(dir.path().join("Files/demo.txt")).unwrap(), b"abc");
        assert!(doc.exists());
    }
}
