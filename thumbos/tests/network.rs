use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fs,
    io::{self, BufReader, Cursor, Read, Write},
    sync::{Arc, Mutex},
};
use thumbos::{
    rest::Network,
    storage::{Drive, room},
};

#[test]
fn low_space_does_not_wrap_or_spend_reserve() {
    for reserve in [65536, 262144] {
        assert!(room(reserve + 1, 1, reserve));
        assert!(!room(reserve + 1, 2, reserve));
        assert!(!room(reserve - 1, 0, reserve));
        assert!(!room(u64::MAX, u64::MAX, reserve));
    }
}

#[derive(Default)]
struct TestStream {
    request: Cursor<Vec<u8>>,
    reply: Vec<u8>,
}
impl Read for TestStream {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.request.read(b)
    }
}
impl Write for TestStream {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.reply.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn request(
    n: &Network,
    verb: &str,
    path: &str,
    role: &str,
    size: u64,
    bytes: &[u8],
    status: u16,
) -> Vec<u8> {
    let auth = STANDARD.encode(format!("{role}:example"));
    let request = format!(
        "{verb} /api/v1/{path} HTTP/1.1\r\nHost: chonkster.local:8443\r\nAuthorization: Basic {auth}\r\nX-ThumbOS: 1\r\nContent-Length: {size}\r\n\r\n"
    );
    let mut s = TestStream {
        request: Cursor::new(bytes.to_vec()),
        ..Default::default()
    };
    n.serve(BufReader::new(&mut s), &request).unwrap();
    let pos = s.reply.windows(4).position(|v| v == b"\r\n\r\n").unwrap() + 4;
    let h = std::str::from_utf8(&s.reply[..pos]).unwrap();
    assert!(
        h.starts_with(&format!("HTTP/1.1 {status} ")),
        "{verb} {path} {h}"
    );
    s.reply.split_off(pos)
}
#[test]
fn file_grants_are_scoped_and_cannot_administer() {
    let dir = tempfile::tempdir().unwrap();
    let a = Drive::create(&dir.path().join("flash")).unwrap();
    let b = Drive::create(&dir.path().join("sd")).unwrap();
    let sd = Arc::new(Mutex::new(Some(b)));
    let n = Network {
        flash: &a,
        sd: &sd,
        keys: ["example"; 4],
    };
    request(&n, "GET", "sd", "viewer", 0, &[], 401);
    for (role, volume, other) in [("sd", "sd", "flash"), ("flash", "flash", "sd")] {
        let edit = format!("{role}-edit");
        request(&n, "GET", volume, role, 0, &[], 200);
        request(&n, "GET", other, &edit, 0, &[], 403);
        request(&n, "GET", "resources", &edit, 0, &[], 403);
        for action in ["mount", "eject", "scan"] {
            request(
                &n,
                "POST",
                &format!("{volume}/{action}"),
                &edit,
                0,
                &[],
                403,
            );
        }
        let path = format!("{volume}/files?path=hello");
        request(&n, "PUT", &path, role, 2, b"ok", 403);
        request(&n, "PUT", &path, &edit, 2, b"ok", 201);
        assert_eq!(request(&n, "GET", &path, role, 0, &[], 200), b"ok");
    }
    sd.lock().unwrap().take();
    request(&n, "GET", "sd", "sd", 0, &[], 409);
    request(&n, "GET", "flash", "flash", 0, &[], 200);
}
#[test]
fn incomplete_upload_releases_stage_and_allows_retry() {
    let dir = tempfile::tempdir().unwrap();
    let a = Drive::create(dir.path()).unwrap();
    let n = Network {
        flash: &a,
        sd: &Arc::new(Mutex::new(None)),
        keys: ["example"; 4],
    };
    let path = "flash/files?path=sample";
    request(&n, "PUT", path, "flash-edit", 2147483648, &[], 413);
    let bytes = vec![61; 60000];
    request(&n, "PUT", path, "flash-edit", 60000, &bytes[..53000], 400);
    assert!(a.lock().unwrap().idle().is_ok());
    assert_eq!(fs::read_dir(dir.path().join("Staging")).unwrap().count(), 0);
    assert!(!dir.path().join("Files/sample").exists());
    request(&n, "PUT", path, "flash-edit", 60000, &bytes, 201);
    assert_eq!(request(&n, "GET", path, "flash", 0, &[], 200), bytes);
}

#[test]
fn conditional_note_save_rejects_stale_editor_and_preserves_original() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let drive = Drive::create(dir.path()).unwrap();
    let n = Network {
        flash: &drive,
        sd: &Arc::new(Mutex::new(None)),
        keys: ["example"; 4],
    };
    let path = "flash/files?path=note.txt";
    request(&n, "PUT", path, "flash-edit", 3, b"old", 201);
    let save = |bytes: &[u8], prior: &[u8], user: &str, valid: bool, status: u16| {
        let auth = STANDARD.encode(format!("{user}:example"));
        let hash = Sha256::digest(if valid { bytes } else { b"incorrect" });
        let header = format!(
            "PUT /api/v1/{path} HTTP/1.1\r\nHost: chonkster.local:8443\r\nAuthorization: Basic {auth}\r\nX-ThumbOS: 1\r\nContent-Length: {}\r\nX-Previous-SHA256: {:x}\r\nX-SHA256: {hash:x}\r\n\r\n",
            bytes.len(),
            Sha256::digest(prior)
        );
        let mut s = TestStream {
            request: Cursor::new(bytes.to_vec()),
            ..Default::default()
        };
        n.serve(BufReader::new(&mut s), &header).unwrap();
        assert!(
            s.reply
                .starts_with(format!("HTTP/1.1 {status} ").as_bytes()),
            "{}",
            String::from_utf8_lossy(&s.reply)
        );
    };
    save(b"changed", b"old", "flash", true, 403);
    save(b"changed", b"old", "flash-edit", false, 422);
    save(&vec![0; 65537], b"old", "flash-edit", true, 400);
    save(b"new", b"old", "flash-edit", true, 201);
    save(b"stale", b"old", "flash-edit", true, 409);
    assert_eq!(request(&n, "GET", path, "flash", 0, &[], 200), b"new");
    let backups = fs::read_dir(dir.path().join("Trash"))
        .unwrap()
        .collect::<io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read(backups[0].path()).unwrap(), b"old");
    assert_eq!(fs::read_dir(dir.path().join("Staging")).unwrap().count(), 0);
}

#[test]
fn only_clean_authorized_reads_can_reuse_a_connection() {
    let dir = tempfile::tempdir().unwrap();
    let flash = Drive::create(dir.path()).unwrap();
    let net = Network {
        flash: &flash,
        sd: &Arc::new(Mutex::new(None)),
        keys: ["example"; 4],
    };
    for (method, role, extra, allow) in [
        ("GET", "flash", "", true),
        ("GET", "flash", "Connection: close\r\n", false),
        ("GET", "flash", "Content-Length: 1\r\n", false),
        ("GET", "sd", "", false),
        ("GET", "guest", "", false),
        ("POST", "flash", "", false),
    ] {
        let mut s = TestStream::default();
        let auth = STANDARD.encode(format!("{role}:example"));
        let request = format!(
            "{method} /api/v1/flash HTTP/1.1\r\nHost: chonkster.local:8443\r\nAuthorization: Basic {auth}\r\nX-ThumbOS-Session: reuse\r\n{extra}\r\n"
        );
        assert_eq!(
            net.serve_next(&mut BufReader::new(&mut s), &request, true)
                .unwrap(),
            allow
        );
        assert_eq!(
            String::from_utf8(s.reply)
                .unwrap()
                .contains("Connection: keep-alive"),
            allow
        );
    }
}
