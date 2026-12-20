//! Private media library. All on-card paths are single validated names under
//! Files/Media. Only the uploader can stage new files. There is no delete API.
use crate::storage::{self, Shared};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{Arc, Mutex},
};

pub type Rack = Arc<Mutex<Option<Shared>>>;
#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub bytes: u64,
}
pub fn mime(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "ogv" => Some("video/ogg"),
        "mov" => Some("video/quicktime"),
        _ => None,
    }
}
pub fn id(name: &str) -> String {
    URL_SAFE_NO_PAD.encode(name)
}
fn decode(s: &str) -> Option<String> {
    let name = String::from_utf8(URL_SAFE_NO_PAD.decode(s).ok()?).ok()?;
    storage::valid(&name).ok()?;
    mime(&name)?;
    Some(name)
}
struct Lease(Shared);
impl Lease {
    fn acquire(rack: &Rack, upload: bool) -> Option<Self> {
        let lock = rack.lock().ok()?;
        let drive = lock.as_ref()?.clone();
        let mut d = drive.lock().ok()?;
        if !d.mounted || (upload && (d.writable().is_err() || d.idle().is_err())) {
            return None;
        }
        d.media += 1;
        d.active += 1;
        drop(d);
        Some(Self(drive))
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let mut d = self.0.lock().unwrap();
        d.active -= 1;
        d.media -= 1;
    }
}

// Inclusive byte ranges, including open-ended and suffix requests.
pub fn range(header: &str, len: u64) -> Option<(u64, u64)> {
    let last = len.checked_sub(1)?;
    let (a, b) = header.strip_prefix("bytes=")?.split_once('-')?;
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    if a.is_empty() {
        let n = number(b)?;
        return (n > 0).then_some((len.saturating_sub(n), last));
    }
    let a = number(a)?;
    let b = if b.is_empty() {
        last
    } else {
        number(b)?.min(last)
    };
    (a <= b).then_some((a, b))
}
pub(crate) fn headers(
    w: &mut impl Write,
    code: &str,
    kind: &str,
    size: u64,
    extra: &str,
) -> io::Result<()> {
    let text = format!(
        "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {size}\r\nConnection: close\r\nCache-Control: private, no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; media-src 'self'; frame-ancestors 'none'; base-uri 'none'\r\n{extra}\r\n"
    );
    w.write_all(text.as_bytes())
}
pub fn html(w: &mut impl Write, head: bool, body: &[u8]) -> io::Result<()> {
    headers(
        w,
        "200 OK",
        "text/html; charset=utf-8",
        body.len() as u64,
        "",
    )?;
    if !head {
        w.write_all(body)?;
    }
    Ok(())
}
pub fn player_page(w: &mut impl Write, head: bool, restricted: bool) -> io::Result<()> {
    if restricted {
        let page = include_str!("player.html").replace(
            "<html lang=\"en\">",
            "<html lang=\"en\" data-private=\"true\">",
        );
        html(w, head, page.as_bytes())
    } else {
        html(w, head, include_bytes!("player.html"))
    }
}
fn message(w: &mut impl Write, code: &str, body: &str) -> io::Result<()> {
    headers(w, code, "text/plain", body.len() as u64, "")?;
    w.write_all(body.as_bytes())
}
pub(crate) fn valid_key(got: &str, want: &str) -> bool {
    got.len() == want.len()
        && got
            .bytes()
            .zip(want.bytes())
            .fold(0u8, |a, (b, c)| a | (b ^ c))
            == 0
}
pub(crate) fn read_header(reader: &mut impl BufRead) -> io::Result<String> {
    let mut s = String::new();
    let mut bounded = reader.take(8192);
    while bounded.read_line(&mut s)? > 0 {
        if s.ends_with("\r\n\r\n") {
            return Ok(s);
        }
    }
    storage::fail("Missing or oversized HTTP headers")
}

#[cfg(not(target_os = "espidf"))]
pub fn serve(
    stream: &mut (impl Read + Write),
    rack: &Rack,
    viewer: &str,
    writer: &str,
) -> io::Result<()> {
    let mut input = BufReader::with_capacity(16384, stream);
    let request = read_header(&mut input)?;
    serve_request(input, &request, rack, viewer, writer, ["", ""])
}

pub fn serve_request(
    mut input: BufReader<&mut (impl Read + Write)>,
    request: &str,
    rack: &Rack,
    viewer: &str,
    writer: &str,
    private: [&str; 2],
) -> io::Result<()> {
    let mut parts = request.lines().next().unwrap_or("").split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let get = |key: &str| {
        request
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    let auth = get("Authorization").unwrap_or("");
    let upload = path.starts_with("/api/sync/");
    let restricted = if upload {
        !private[1].is_empty() && valid_key(auth, &format!("Bearer {}", private[1]))
    } else {
        !private[0].is_empty()
            && valid_key(
                auth,
                &format!("Basic {}", STANDARD.encode(format!("matt:{}", private[0]))),
            )
    };
    let allowed = restricted
        || if upload {
            !writer.is_empty() && valid_key(auth, &format!("Bearer {writer}"))
        } else {
            !viewer.is_empty()
                && valid_key(
                    auth,
                    &format!("Basic {}", STANDARD.encode(format!("viewer:{viewer}"))),
                )
        };
    let w = input.get_mut();
    if !allowed {
        return headers(
            w,
            "401 Unauthorized",
            "text/plain",
            0,
            "WWW-Authenticate: Basic realm=\"thumbOS Media\"\r\n",
        );
    }
    if get("Transfer-Encoding").is_some()
        || !(matches!(method, "GET" | "HEAD") || (method == "PUT" && upload))
    {
        return message(w, "400 Bad Request", "Unsupported request");
    }
    let head = method == "HEAD";
    if path == "/" {
        return player_page(w, head, restricted);
    }
    let Some(lease) = Lease::acquire(rack, upload) else {
        return message(
            w,
            "503 Service Unavailable",
            "Check SD mount, write protection or active transfers.",
        );
    };
    let (dir, staging) = lease.0.lock().unwrap().media_paths(restricted);
    if dir.try_exists()?
        && !fs::symlink_metadata(&dir)
            .or_else(|_| fs::metadata(&dir))?
            .is_dir()
    {
        return message(w, "409 Conflict", "Invalid media directory");
    }
    if path == "/api/media" {
        let mut list = vec![];
        if dir.try_exists()? {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if mime(&name).is_some()
                    && storage::valid(&name).is_ok()
                    && entry.metadata()?.is_file()
                {
                    list.push(Entry {
                        id: id(&name),
                        name,
                        bytes: entry.metadata()?.len(),
                    });
                    if list.len() == 512 {
                        break;
                    }
                }
            }
        }
        list.sort_by_cached_key(|v| v.name.to_lowercase());
        let body = serde_json::to_vec(&list)?;
        headers(w, "200 OK", "application/json", body.len() as u64, "")?;
        return if head { Ok(()) } else { w.write_all(&body) };
    }
    if let Some(name) = path.strip_prefix("/video/").and_then(decode) {
        let Ok(path) = storage::child(&dir, &name) else {
            return message(w, "404 Not Found", "Video missing");
        };
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut extra = String::from("Accept-Ranges: bytes\r\n");
        let mut prefix = 0;
        let (status, size) = if let Some(raw) = get("Range") {
            let Some((start, end)) = range(raw, len) else {
                return headers(
                    w,
                    "416 Range Not Satisfiable",
                    "text/plain",
                    0,
                    &format!("Content-Range: bytes */{len}\r\n"),
                );
            };
            // Keep multi-sector reads aligned even after arbitrary browser seeks.
            prefix = (512 - start % 512) % 512;
            file.seek(SeekFrom::Start(start))?;
            extra.push_str(&format!("Content-Range: bytes {start}-{end}/{len}\r\n"));
            ("206 Partial Content", end - start + 1)
        } else {
            ("200 OK", len)
        };
        headers(w, status, mime(&name).unwrap(), size, &extra)?;
        if !head {
            let prefix = prefix.min(size) as usize;
            if prefix > 0 {
                let mut first = [0u8; 512];
                file.read_exact(&mut first[..prefix])?;
                w.write_all(&first[..prefix])?;
            }
            pump(&mut file, w, size - prefix as u64)?;
        }
        return Ok(());
    }
    let Some(name) = path.strip_prefix("/api/sync/").and_then(decode) else {
        return message(w, "404 Not Found", "Unknown path");
    };
    let hash = get("X-SHA256").unwrap_or("");
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return message(w, "400 Bad Request", "Missing digest");
    }
    #[cfg(target_os = "espidf")]
    if let Some(seconds) = get("X-Time")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|s| (1_577_836_800..4_102_444_800).contains(s))
    {
        let now = esp_idf_sys::timeval {
            tv_sec: seconds as _,
            tv_usec: 0,
        };
        unsafe {
            esp_idf_sys::settimeofday(&now, std::ptr::null());
        }
    }
    let target = dir.join(&name);
    let prefix = if restricted { "restricted" } else { "movie" };
    let tmp = staging.join(format!("{prefix}-{hash}.partial"));
    if target.try_exists()? {
        if method == "GET" && digest(&target)? == hash {
            return message(w, "200 OK", "complete");
        }
        return message(
            w,
            "409 Conflict",
            "Different file already exists. Choose another name.",
        );
    }
    let offset = if tmp.try_exists()? {
        fs::metadata(&tmp)?.len()
    } else {
        0
    };
    if method == "GET" {
        return message(w, "200 OK", &offset.to_string());
    }
    let num = |key| get(key).and_then(|n| n.parse::<u64>().ok());
    let (Some(start), Some(total), Some(size)) =
        (num("X-Offset"), num("X-Total"), num("Content-Length"))
    else {
        return message(w, "400 Bad Request", "Supply offset, total and length");
    };
    if size > 4 * 1024 * 1024 {
        return message(w, "413 Payload Too Large", "Chunk limit is 4 MiB");
    }
    if total == 0
        || total > i32::MAX as u64
        || offset != start
        || start.checked_add(size).is_none_or(|end| end > total)
    {
        return message(w, "409 Conflict", "Bad offset or unsupported file size");
    }
    if !storage::room(lease.0.lock().unwrap().disk()?.free, total - start, 262144) {
        return message(w, "507 Insufficient Storage", "SD card full");
    }
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    // The C6 and SD card share an SDMMC controller. Finish receiving a
    // bounded request into PSRAM before switching to sustained SD writes.
    let mut batch = Vec::new();
    batch
        .try_reserve_exact(size as usize + 128)
        .map_err(io::Error::other)?;
    batch.resize(size as usize + 128, 0);
    let skip = batch.as_ptr().align_offset(128);
    let chunk = &mut batch[skip..skip + size as usize];
    input.read_exact(chunk)?;
    let mut file = OpenOptions::new().create(true).append(true).open(&tmp)?;
    if file.metadata()?.len() != start {
        return message(input.get_mut(), "409 Conflict", "Stage changed");
    }
    for piece in chunk.chunks(16384) {
        file.write_all(piece)?;
    }
    file.sync_all()?;
    drop(file);
    let w = input.get_mut();
    if start + size == total {
        if digest(&tmp)? != hash {
            fs::remove_file(tmp)?;
            return message(w, "422 Unprocessable Content", "Checksum mismatch");
        }
        storage::vacant(&dir, &name)?;
        fs::rename(tmp, target)?;
        message(w, "201 Created", "complete")
    } else {
        message(w, "200 OK", &(start + size).to_string())
    }
}

// A misaligned PSRAM buffer makes IDF split a multi-sector request into
// individual 512-byte transactions. Keep reads and writes on cache boundaries.
fn aligned(storage: &mut [u8]) -> &mut [u8] {
    let skip = storage.as_ptr().align_offset(128);
    &mut storage[skip..skip + 32768]
}
fn pump(input: &mut impl Read, out: &mut impl Write, mut count: u64) -> io::Result<()> {
    let mut storage = vec![0; 32768 + 128];
    let buf = aligned(&mut storage);
    while count != 0 {
        let n = count.min(buf.len() as u64) as usize;
        input.read_exact(&mut buf[..n])?;
        out.write_all(&buf[..n])?;
        count -= n as u64;
    }
    Ok(())
}
#[cfg(target_os = "espidf")]
fn digest(path: &Path) -> io::Result<String> {
    use esp_idf_sys as sys;
    struct Context(sys::mbedtls_sha256_context);
    impl Drop for Context {
        fn drop(&mut self) {
            unsafe {
                sys::mbedtls_sha256_free(&mut self.0);
            }
        }
    }
    let mut file = File::open(path)?;
    let mut storage = vec![0u8; 32768 + 128];
    let buffer = aligned(&mut storage);
    let mut ctx = Context(Default::default());
    let mut hash = [0u8; 32];
    let check = |code| {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::other("SD digest failed"))
        }
    };
    // mbedTLS owns the hardware accelerator while processing each block.
    unsafe {
        sys::mbedtls_sha256_init(&mut ctx.0);
        check(sys::mbedtls_sha256_starts(&mut ctx.0, 0))?;
        loop {
            let n = file.read(buffer)?;
            if n == 0 {
                break;
            }
            check(sys::mbedtls_sha256_update(&mut ctx.0, buffer.as_ptr(), n))?;
        }
        check(sys::mbedtls_sha256_finish(&mut ctx.0, hash.as_mut_ptr()))?;
    }
    Ok(hash.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(not(target_os = "espidf"))]
fn digest(path: &Path) -> io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 32768];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
