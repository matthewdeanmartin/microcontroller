//! Over-the-air updates: a signed bundle streamed into the spare app slot
//! (`spec/OTA.md`). The same code runs on the desktop ([`FileSlot`]) and on
//! a board (`esp::ota::EspSlot`), so the format and every refusal are tested
//! with `cargo test`.
//!
//! A bundle (`.mfw`) is: [`MAGIC`], manifest length (u32 LE), the manifest
//! (JSON), a 64-byte Ed25519 signature over the manifest, then the image.
//! The board checks the signature, app, board and chip **before writing a
//! byte**, then hashes the image as it streams and checks the SHA-256, the
//! size, the image's own chip id and that the image carries this board's
//! marker. Only then is the spare slot made bootable. Anything else leaves
//! the running image and the boot choice untouched.
//!
//! The signing key is the household's own (`ota-tool keygen`, kept under
//! `.local/`); only its public half is compiled into firmware.
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::path::PathBuf;

pub const MAGIC: &[u8; 8] = b"MFWOTA1\0";
const MAX_MANIFEST: usize = 4096;
const SIGNATURE: usize = 64;
const CHUNK: usize = 4096;

/// What a bundle says it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub app: String,
    /// The board marker the image must carry, e.g.
    /// `ISSUE_TRACKER-BOARD:ops:ops.local;`.
    pub board: String,
    /// esptool's chip name (`esp32s3`), or `desktop`.
    pub chip: String,
    pub version: String,
    pub size: u64,
    /// Hex SHA-256 of the image.
    pub sha256: String,
}

impl Manifest {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"app\":{},\"board\":{},\"chip\":{},\"version\":{},\"size\":{},\"sha256\":{}}}",
            json_str(&self.app),
            json_str(&self.board),
            json_str(&self.chip),
            json_str(&self.version),
            self.size,
            json_str(&self.sha256)
        )
    }

    /// The flat object [`to_json`](Self::to_json) writes; nothing else.
    pub fn from_json(text: &str) -> Option<Manifest> {
        let body = text.trim().strip_prefix('{')?.strip_suffix('}')?;
        let mut m = Manifest::default();
        let mut rest = body;
        while !rest.trim().is_empty() {
            let (key, after) = take_str(rest.trim_start())?;
            let after = after.trim_start().strip_prefix(':')?.trim_start();
            let after = if key == "size" {
                let end = after
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(after.len());
                m.size = after[..end].parse().ok()?;
                &after[end..]
            } else {
                let (value, after) = take_str(after)?;
                match key.as_str() {
                    "app" => m.app = value,
                    "board" => m.board = value,
                    "chip" => m.chip = value,
                    "version" => m.version = value,
                    "sha256" => m.sha256 = value,
                    _ => {}
                }
                after
            };
            rest = after.trim_start();
            rest = rest.strip_prefix(',').unwrap_or(rest);
        }
        Some(m)
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A JSON string at the start of `s` (escapes `\"` and `\\` only, as
/// [`json_str`] writes for printable text), and what follows it.
fn take_str(s: &str) -> Option<(String, &str)> {
    let s = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &s[i + 1..])),
            '\\' => out.push(chars.next()?.1),
            c => out.push(c),
        }
    }
    None
}

/// Builds a bundle (the build machine's side).
pub fn bundle(manifest: &Manifest, seed: &[u8; 32], image: &[u8]) -> Vec<u8> {
    let key = ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new(*seed));
    let json = manifest.to_json();
    let signature = key.sk.sign(json.as_bytes(), None);
    let mut out = Vec::with_capacity(image.len() + json.len() + 80);
    out.extend_from_slice(MAGIC);
    out.extend((json.len() as u32).to_le_bytes());
    out.extend_from_slice(json.as_bytes());
    out.extend_from_slice(signature.as_ref());
    out.extend_from_slice(image);
    out
}

/// The public half of a seed, for compiling into firmware.
pub fn public_key(seed: &[u8; 32]) -> [u8; 32] {
    let key = ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new(*seed));
    *key.pk
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Parses a 64-character hex key.
pub fn parse_key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

/// What this board accepts.
pub struct Expect<'a> {
    pub app: &'a str,
    pub marker: &'a str,
    pub chip: &'a str,
    /// Image header chip id (esptool numbering: esp32s3 = 9), `None` on the desktop.
    pub chip_id: Option<u16>,
    /// One or two keys (two while rotating).
    pub keys: &'a [[u8; 32]],
    pub max_size: u64,
}

/// Where an image goes: the spare app slot.
pub trait Slot {
    fn begin(&mut self, size: u64) -> io::Result<()>;
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Validates the written image and makes it the next boot.
    fn commit(&mut self) -> io::Result<()>;
    /// Gives up: the spare slot stays unbootable.
    fn abort(&mut self);
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a bundle, or a damaged one.
    Format(String),
    /// Signed by a key this board does not trust.
    Signature,
    /// For another app, board or chip, or too big.
    Wrong(String),
    /// The image is not what the manifest promised.
    Mismatch(String),
    /// Reading the upload or writing flash failed.
    Io(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Format(m) => write!(f, "not a valid update bundle: {m}"),
            Refused::Signature => {
                write!(f, "the bundle is not signed by this household's update key")
            }
            Refused::Wrong(m) => write!(f, "this update is not for this board: {m}"),
            Refused::Mismatch(m) => write!(f, "the image does not match its manifest: {m}"),
            Refused::Io(m) => write!(f, "the update failed while writing: {m}"),
        }
    }
}

fn read_exact(r: &mut dyn Read, buf: &mut [u8]) -> Result<(), Refused> {
    r.read_exact(buf)
        .map_err(|e| Refused::Format(format!("truncated ({e})")))
}

/// Reads and checks the header. Nothing is written.
pub fn header(r: &mut dyn Read, expect: &Expect<'_>) -> Result<Manifest, Refused> {
    let mut magic = [0u8; 8];
    read_exact(r, &mut magic)?;
    if &magic != MAGIC {
        return Err(Refused::Format(
            "wrong magic (build it with ota-tool bundle)".into(),
        ));
    }
    let mut len = [0u8; 4];
    read_exact(r, &mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > MAX_MANIFEST {
        return Err(Refused::Format(format!("manifest of {len} bytes")));
    }
    let mut json = vec![0u8; len];
    read_exact(r, &mut json)?;
    let mut sig = [0u8; SIGNATURE];
    read_exact(r, &mut sig)?;
    let signature = ed25519_compact::Signature::new(sig);
    let trusted = expect.keys.iter().any(|k| {
        ed25519_compact::PublicKey::new(*k)
            .verify(&json, &signature)
            .is_ok()
    });
    if !trusted {
        return Err(Refused::Signature);
    }
    let text =
        std::str::from_utf8(&json).map_err(|_| Refused::Format("manifest is not UTF-8".into()))?;
    let m = Manifest::from_json(text)
        .ok_or_else(|| Refused::Format("manifest is not readable".into()))?;
    if m.app != expect.app {
        return Err(Refused::Wrong(format!(
            "app {} (this is {})",
            m.app, expect.app
        )));
    }
    if m.board != expect.marker {
        return Err(Refused::Wrong(format!(
            "board {} (this is {})",
            m.board, expect.marker
        )));
    }
    if m.chip != expect.chip {
        return Err(Refused::Wrong(format!(
            "chip {} (this is {})",
            m.chip, expect.chip
        )));
    }
    if m.size == 0 || m.size > expect.max_size {
        return Err(Refused::Wrong(format!(
            "{} bytes; the slot holds {}",
            m.size, expect.max_size
        )));
    }
    if parse_key(&m.sha256).is_none() {
        return Err(Refused::Format("sha256 is not 64 hex digits".into()));
    }
    Ok(m)
}

/// Streams a whole bundle into `slot` and makes it the next boot, or
/// refuses and leaves everything as it was.
pub fn receive(
    r: &mut dyn Read,
    expect: &Expect<'_>,
    slot: &mut dyn Slot,
) -> Result<Manifest, Refused> {
    let m = header(r, expect)?;
    slot.begin(m.size).map_err(|e| Refused::Io(e.to_string()))?;
    let result = stream(r, &m, expect, slot);
    match result {
        Ok(()) => match slot.commit() {
            Ok(()) => Ok(m),
            Err(e) => {
                slot.abort();
                Err(Refused::Mismatch(format!(
                    "the slot rejected the image ({e})"
                )))
            }
        },
        Err(e) => {
            slot.abort();
            Err(e)
        }
    }
}

fn stream(
    r: &mut dyn Read,
    m: &Manifest,
    expect: &Expect<'_>,
    slot: &mut dyn Slot,
) -> Result<(), Refused> {
    let mut hash = Sha256::new();
    let mut left = m.size;
    let mut buf = vec![0u8; CHUNK];
    let marker = expect.marker.as_bytes();
    // The marker may straddle two chunks: keep the tail of the last one.
    let mut tail: Vec<u8> = Vec::new();
    let mut found = marker.is_empty();
    let mut first = true;
    while left > 0 {
        let want = (left as usize).min(CHUNK);
        let n = r
            .read(&mut buf[..want])
            .map_err(|e| Refused::Io(format!("upload interrupted ({e})")))?;
        if n == 0 {
            return Err(Refused::Mismatch(format!("{left} bytes short")));
        }
        let chunk = &buf[..n];
        if first {
            first = false;
            if let Some(id) = expect.chip_id {
                // ESP image header: magic 0xE9, chip id at bytes 12-13.
                if chunk.len() < 14
                    || chunk[0] != 0xE9
                    || u16::from_le_bytes([chunk[12], chunk[13]]) != id
                {
                    return Err(Refused::Wrong("the image is for another chip".into()));
                }
            }
        }
        if !found {
            tail.extend_from_slice(chunk);
            found = tail.windows(marker.len()).any(|w| w == marker);
            let keep = tail.len().saturating_sub(marker.len() - 1);
            tail.drain(..keep);
        }
        hash.update(chunk);
        slot.write(chunk).map_err(|e| Refused::Io(e.to_string()))?;
        left -= n as u64;
    }
    let mut extra = [0u8; 1];
    if r.read(&mut extra).map_err(|e| Refused::Io(e.to_string()))? != 0 {
        return Err(Refused::Mismatch(
            "more bytes than the manifest says".into(),
        ));
    }
    if hex(&hash.finalize()) != m.sha256.to_ascii_lowercase() {
        return Err(Refused::Mismatch("SHA-256 differs".into()));
    }
    if !found {
        return Err(Refused::Wrong(
            "the image does not carry this board's marker".into(),
        ));
    }
    Ok(())
}

/// An app's network updates: what this board accepts, where images go, and
/// what happens after one is installed. The board and the desktop differ
/// only in the slot and the restart.
pub struct Updater {
    pub app: &'static str,
    /// The marker every image for this board carries (and a new one must).
    pub marker: String,
    pub chip: &'static str,
    pub chip_id: Option<u16>,
    pub keys: Vec<[u8; 32]>,
    pub max_size: u64,
    /// The running image's version, as its bundle names it.
    pub version: String,
    pub slot: Box<dyn Fn() -> Box<dyn Slot> + Send + Sync>,
    /// After a successful install: restart into it (the board), or nothing.
    pub installed: Box<dyn Fn() + Send + Sync>,
    /// `(available, running slot, on trial)`.
    pub state: Box<dyn Fn() -> (bool, String, bool) + Send + Sync>,
    pub last: std::sync::Mutex<String>,
}

/// What `GET /api/v1/ota` reports, the same for every app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub available: bool,
    pub reason: String,
    pub running: String,
    pub trial: bool,
    pub version: String,
    pub last: String,
}

impl Status {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"available\":{},\"reason\":{},\"running\":{},\"trial\":{},\"version\":{},\"last\":{}}}",
            self.available,
            json_str(&self.reason),
            json_str(&self.running),
            self.trial,
            json_str(&self.version),
            json_str(&self.last)
        )
    }
}

impl Updater {
    /// Streams one bundle in; the result is remembered for [`status`](Self::status).
    pub fn install(&self, body: &mut dyn Read) -> Result<Manifest, Refused> {
        let expect = Expect {
            app: self.app,
            marker: &self.marker,
            chip: self.chip,
            chip_id: self.chip_id,
            keys: &self.keys,
            max_size: self.max_size,
        };
        let mut slot = (self.slot)();
        let result = receive(body, &expect, slot.as_mut());
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = match &result {
            Ok(m) => format!("installed {}; restarting into it", m.version),
            Err(e) => format!("refused: {e}"),
        };
        result
    }

    pub fn status(&self) -> Status {
        let (available, running, trial) = (self.state)();
        Status {
            available: available && !self.keys.is_empty(),
            reason: if !available {
                "the partition table has no spare app slot (one USB re-layout first)".into()
            } else if self.keys.is_empty() {
                "no update key was compiled in (make ota-key, then rebuild)".into()
            } else {
                String::new()
            },
            running,
            trial,
            version: self.version.clone(),
            last: self.last.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        }
    }
}

/// The desktop's spare slot: a file, made "bootable" by a rename.
pub struct FileSlot {
    pub dir: PathBuf,
    file: Option<std::fs::File>,
}

impl FileSlot {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            file: None,
        }
    }
}

impl Slot for FileSlot {
    fn begin(&mut self, _size: u64) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        self.file = Some(std::fs::File::create(self.dir.join("next.part"))?);
        Ok(())
    }
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("not begun"))?
            .write_all(bytes)
    }
    fn commit(&mut self) -> io::Result<()> {
        self.file
            .take()
            .ok_or_else(|| io::Error::other("not begun"))?
            .sync_all()?;
        std::fs::rename(self.dir.join("next.part"), self.dir.join("next.bin"))
    }
    fn abort(&mut self) {
        self.file = None;
        let _ = std::fs::remove_file(self.dir.join("next.part"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: [u8; 32] = [7; 32];
    const MARKER: &str = "DEMO-BOARD:ops:ops.local;";

    fn image() -> Vec<u8> {
        let mut img = vec![0u8; 10_000];
        img[0] = 0xE9;
        img[12..14].copy_from_slice(&9u16.to_le_bytes());
        // Straddles the 4096-byte chunk boundary on purpose.
        img[4090..4090 + MARKER.len()].copy_from_slice(MARKER.as_bytes());
        img
    }

    fn manifest(img: &[u8]) -> Manifest {
        Manifest {
            app: "demo".into(),
            board: MARKER.into(),
            chip: "esp32s3".into(),
            version: "1.2.3+abc".into(),
            size: img.len() as u64,
            sha256: sha256_hex(img),
        }
    }

    fn expect(keys: &[[u8; 32]]) -> Expect<'_> {
        Expect {
            app: "demo",
            marker: MARKER,
            chip: "esp32s3",
            chip_id: Some(9),
            keys,
            max_size: 0x300000,
        }
    }

    struct Memory {
        data: Vec<u8>,
        committed: bool,
        aborted: bool,
        begun: bool,
    }

    impl Slot for Memory {
        fn begin(&mut self, _: u64) -> io::Result<()> {
            self.begun = true;
            Ok(())
        }
        fn write(&mut self, b: &[u8]) -> io::Result<()> {
            self.data.extend_from_slice(b);
            Ok(())
        }
        fn commit(&mut self) -> io::Result<()> {
            self.committed = true;
            Ok(())
        }
        fn abort(&mut self) {
            self.aborted = true;
        }
    }

    fn slot() -> Memory {
        Memory {
            data: Vec::new(),
            committed: false,
            aborted: false,
            begun: false,
        }
    }

    #[test]
    fn a_signed_bundle_for_this_board_installs() {
        let img = image();
        let b = bundle(&manifest(&img), &SEED, &img);
        let keys = [public_key(&SEED)];
        let mut s = slot();
        let m = receive(&mut &b[..], &expect(&keys), &mut s).unwrap();
        assert_eq!(m.version, "1.2.3+abc");
        assert!(s.committed);
        assert_eq!(s.data, img);
    }

    #[test]
    fn the_manifest_round_trips_including_quotes() {
        let mut m = manifest(&image());
        m.version = "v\"1\\2".into();
        assert_eq!(Manifest::from_json(&m.to_json()), Some(m));
    }

    #[test]
    fn refusals_write_nothing_or_abort() {
        let img = image();
        let keys = [public_key(&SEED)];
        // Another household's key: refused before a byte is written.
        let b = bundle(&manifest(&img), &[9; 32], &img);
        let mut s = slot();
        assert_eq!(
            receive(&mut &b[..], &expect(&keys), &mut s),
            Err(Refused::Signature)
        );
        assert!(!s.begun);
        // Another board.
        let mut other = manifest(&img);
        other.board = "DEMO-BOARD:s2:housemetrics.local;".into();
        let b = bundle(&other, &SEED, &img);
        let mut s = slot();
        assert!(matches!(
            receive(&mut &b[..], &expect(&keys), &mut s),
            Err(Refused::Wrong(_))
        ));
        assert!(!s.begun);
        // Tampered image: the hash catches it, the slot is abandoned.
        let mut b = bundle(&manifest(&img), &SEED, &img);
        let last = b.len() - 1;
        b[last] ^= 1;
        let mut s = slot();
        assert!(matches!(
            receive(&mut &b[..], &expect(&keys), &mut s),
            Err(Refused::Mismatch(_))
        ));
        assert!(s.aborted && !s.committed);
        // Truncated upload.
        let b = bundle(&manifest(&img), &SEED, &img);
        let mut s = slot();
        assert!(matches!(
            receive(&mut &b[..b.len() - 10], &expect(&keys), &mut s),
            Err(Refused::Mismatch(_))
        ));
        assert!(s.aborted);
        // Not a bundle at all.
        let mut s = slot();
        assert!(matches!(
            receive(&mut &img[..], &expect(&keys), &mut s),
            Err(Refused::Format(_))
        ));
    }

    #[test]
    fn an_image_without_the_marker_or_for_another_chip_is_refused() {
        let keys = [public_key(&SEED)];
        let mut img = image();
        img[4090..4090 + MARKER.len()].fill(0);
        let b = bundle(&manifest(&img), &SEED, &img);
        let mut s = slot();
        let err = receive(&mut &b[..], &expect(&keys), &mut s).unwrap_err();
        assert!(err.to_string().contains("marker"), "{err}");
        let mut img = image();
        img[12] = 2;
        let b = bundle(&manifest(&img), &SEED, &img);
        assert!(matches!(
            receive(&mut &b[..], &expect(&keys), &mut slot()),
            Err(Refused::Wrong(_))
        ));
    }

    #[test]
    fn a_rotated_key_is_accepted_beside_the_old_one() {
        let img = image();
        let b = bundle(&manifest(&img), &[3; 32], &img);
        let keys = [public_key(&SEED), public_key(&[3; 32])];
        assert!(receive(&mut &b[..], &expect(&keys), &mut slot()).is_ok());
    }

    #[test]
    fn the_file_slot_appears_only_when_committed() {
        let dir = std::env::temp_dir().join(format!("mf_ota_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let img = image();
        let keys = [public_key(&SEED)];
        let mut tampered = bundle(&manifest(&img), &SEED, &img);
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        let mut s = FileSlot::new(&dir);
        assert!(receive(&mut &tampered[..], &expect(&keys), &mut s).is_err());
        assert!(!dir.join("next.bin").exists() && !dir.join("next.part").exists());
        let b = bundle(&manifest(&img), &SEED, &img);
        receive(&mut &b[..], &expect(&keys), &mut s).unwrap();
        assert_eq!(std::fs::read(dir.join("next.bin")).unwrap(), img);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
