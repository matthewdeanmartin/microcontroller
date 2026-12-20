use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex},
};
use thumbos::{
    media::{self, Rack},
    storage::Drive,
};

struct Wire {
    request: Cursor<Vec<u8>>,
    response: Vec<u8>,
}
impl Read for Wire {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.request.read(out)
    }
}
impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.response.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn request(
    rack: &Rack,
    route: &str,
    key: &str,
    headers: &str,
    body: &[u8],
) -> io::Result<(String, Vec<u8>)> {
    let mut data =
        format!("{route} HTTP/1.1\r\nHost: localhost\r\nAuthorization: {key}\r\n{headers}\r\n")
            .into_bytes();
    data.extend_from_slice(body);
    let mut wire = Wire {
        request: Cursor::new(data),
        response: vec![],
    };
    media::serve(&mut wire, rack, "watch", "publish")?;
    let split = wire
        .response
        .windows(4)
        .position(|s| s == b"\r\n\r\n")
        .unwrap()
        + 4;
    let body = wire.response.split_off(split);
    Ok((String::from_utf8(wire.response).unwrap(), body))
}
fn viewer() -> String {
    format!("Basic {}", STANDARD.encode("viewer:watch"))
}

#[test]
fn restricted_library_migration_and_grants() {
    let (dir, rack) = card();
    let old = dir.path().join("Files/Media");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("sample.mp4"), b"restricted").unwrap();
    let drive = rack.lock().unwrap().clone().unwrap();
    drive.lock().unwrap().prepare_library().unwrap();
    assert!(!old.exists());
    assert!(dir.path().join("Restricted/sample.mp4").is_file());
    fs::create_dir(&old).unwrap();
    fs::write(old.join("sample.mp4"), b"public").unwrap();
    drive.lock().unwrap().prepare_library().unwrap();
    let get = |who: &str| {
        let id = media::id("sample.mp4");
        let auth = STANDARD.encode(who);
        let h = format!("GET /video/{id} HTTP/1.1\r\nAuthorization: Basic {auth}\r\n\r\n");
        let mut wire = Wire {
            request: Cursor::new(vec![]),
            response: vec![],
        };
        media::serve_request(
            io::BufReader::new(&mut wire),
            &h,
            &rack,
            "watch",
            "publish",
            ["private", "add-private"],
        )
        .unwrap();
        let split = wire
            .response
            .windows(4)
            .position(|s| s == b"\r\n\r\n")
            .unwrap()
            + 4;
        wire.response.split_off(split)
    };
    assert_eq!(get("viewer:watch"), b"public");
    assert_eq!(get("matt:private"), b"restricted");
    assert!(get("matt:watch").is_empty());
    assert!(get("viewer:private").is_empty());
}

#[test]
fn migration_does_not_move_unrelated_documents() {
    let (dir, rack) = card();
    let old = dir.path().join("Files/Media");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("readme.txt"), b"text").unwrap();
    let drive = rack.lock().unwrap().clone().unwrap();
    assert!(drive.lock().unwrap().prepare_library().is_err());
    assert!(old.join("readme.txt").exists());
}
fn card() -> (tempfile::TempDir, Rack) {
    let temp = tempfile::tempdir().unwrap();
    let drive = Drive::create(temp.path()).unwrap();
    (temp, Arc::new(Mutex::new(Some(drive))))
}

#[test]
fn inclusive_ranges_and_bounds() {
    for (raw, expected) in [
        ("bytes=0-0", Some((0, 0))),
        ("bytes=3-99", Some((3, 8))),
        ("bytes=3-", Some((3, 8))),
        ("bytes=-2", Some((7, 8))),
        ("bytes=-99", Some((0, 8))),
        ("bytes=-0", None),
        ("bytes=-", None),
        ("bytes=9-", None),
        ("bytes=6-4", None),
        ("bytes=4-5,7-8", None),
        ("bytes=0-18446744073709551616", None),
        ("bytes=+1-2", None),
    ] {
        assert_eq!(media::range(raw, 9), expected, "{raw}");
    }
    assert_eq!(media::range("bytes=0-", 0), None);
}
#[test]
fn library_needs_login_and_sync_is_separate() {
    let (_temp, rack) = card();
    for route in ["GET /", "GET /api/media", "GET /video/x"] {
        for key in ["", "Basic broken", "Bearer publish"] {
            let (h, body) = request(&rack, route, key, "", &[]).unwrap();
            assert!(h.starts_with("HTTP/1.1 401"));
            assert!(body.is_empty());
        }
    }
    assert!(
        request(&rack, "PUT /api/sync/demo", &viewer(), "", &[])
            .unwrap()
            .0
            .contains("401")
    );
    assert!(
        request(&rack, "GET /api/media", &viewer(), "", &[])
            .unwrap()
            .0
            .contains("200 OK")
    );
    for bad in [
        "../foo.mp4",
        "..\\foo.mp4",
        "AUX.webm",
        "C:/foo.mov",
        "video.html",
        "library.mp4:stream.mp4",
    ] {
        let path = format!("GET /video/{}", media::id(bad));
        assert!(
            request(&rack, &path, &viewer(), "", &[])
                .unwrap()
                .0
                .contains("404")
        );
    }
    let drive = rack.lock().unwrap().take().unwrap();
    assert!(drive.lock().unwrap().idle().is_ok());
    assert!(
        request(&rack, "GET /api/media", &viewer(), "", &[])
            .unwrap()
            .0
            .contains("503")
    );
}
#[test]
fn partial_publication_resume_and_seek() {
    let (tmp, rack) = card();
    let name = "Evening #1 — 風.mp4";
    let id = media::id(name);
    let route = format!("/api/sync/{id}");
    let bytes = vec![42u8; 96 * 1024 + 3];
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let upload = |offset: usize, length: usize, b: &[u8]| {
        request(
            &rack,
            &format!("PUT {route}"),
            "Bearer publish",
            &format!(
                "X-SHA256: {hash}\r\nX-Offset: {offset}\r\nX-Total: {}\r\nContent-Length: {length}\r\n",
                bytes.len()
            ),
            b,
        )
    };
    let query = || {
        request(
            &rack,
            &format!("GET {route}"),
            "Bearer publish",
            &format!("X-SHA256: {hash}\r\n"),
            &[],
        )
        .unwrap()
    };
    assert_eq!(query().1, b"0");
    // A partial request cannot advance the last durable checkpoint.
    assert!(upload(0, bytes.len(), &bytes[..49152]).is_err());
    assert_eq!(query().1, b"0");
    assert_eq!(upload(0, 32768, &bytes[..32768]).unwrap().1, b"32768");
    assert_eq!(query().1, b"32768");
    assert_eq!(
        request(&rack, "GET /api/media", &viewer(), "", &[])
            .unwrap()
            .1,
        b"[]"
    );
    assert!(upload(0, 10, &bytes[..10]).unwrap().0.contains("409"));
    let rest = &bytes[32768..];
    assert!(upload(32768, rest.len(), rest).unwrap().0.contains("201"));
    assert_eq!(query().1, b"complete");
    assert_eq!(
        fs::read(tmp.path().join("Files/Media").join(name)).unwrap(),
        bytes
    );
    let list = request(&rack, "GET /api/media", &viewer(), "", &[])
        .unwrap()
        .1;
    assert_eq!(
        serde_json::from_slice::<Vec<media::Entry>>(&list).unwrap()[0].name,
        name
    );
    let play = |method: &str, range: &str| {
        request(
            &rack,
            &format!("{method} /video/{id}"),
            &viewer(),
            range,
            &[],
        )
        .unwrap()
    };
    let (h, b) = play("HEAD", "");
    assert!(h.contains("Content-Length: 98307") && b.is_empty());
    let (h, b) = play("GET", "Range: bytes=32000-33999\r\n");
    assert!(
        h.contains("206 Partial Content") && h.contains("Content-Range: bytes 32000-33999/98307")
    );
    assert_eq!(b, &bytes[32000..34000]);
    assert_eq!(
        play("GET", "Range: bytes=-8\r\n").1,
        &bytes[bytes.len() - 8..]
    );
    assert!(play("GET", "Range: bytes=999999-\r\n").0.contains("416"));
    assert!(upload(0, 2, b"xx").unwrap().0.contains("409"));
    assert!(
        rack.lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .lock()
            .unwrap()
            .idle()
            .is_ok()
    );
}
#[test]
fn checksum_failure_never_publishes_and_protection_blocks_upload() {
    let (tmp, rack) = card();
    let drive = rack.lock().unwrap().clone().unwrap();
    let route = format!("PUT /api/sync/{}", media::id("bad.mp4"));
    let send = || {
        request(
            &rack,
            &route,
            "Bearer publish",
            &format!(
                "X-SHA256: {}\r\nX-Offset: 0\r\nX-Total: 4\r\nContent-Length: 4\r\n",
                "0".repeat(64)
            ),
            b"oops",
        )
        .unwrap()
    };
    drive.lock().unwrap().read_only = true;
    assert!(send().0.contains("503"));
    drive.lock().unwrap().read_only = false;
    assert!(send().0.contains("422"));
    assert!(!tmp.path().join("Files/Media/bad.mp4").exists());
    assert_eq!(fs::read_dir(tmp.path().join("Staging")).unwrap().count(), 0);
    assert!(drive.lock().unwrap().idle().is_ok());
}
