use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, net::TcpListener, time::Duration};
use thumbos::{app::Session, protocol::*, storage::*, transport::*};

fn setup() -> (tempfile::TempDir, Shared, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let drive = Drive::create(tmp.path()).unwrap();
    let session = Session::new(drive.clone());
    (tmp, drive, session)
}
fn view(reply: Reply) -> Box<View> {
    match reply {
        Reply::View(v) => v,
        other => panic!("{other:?}"),
    }
}
fn error(reply: Reply) {
    assert!(matches!(reply, Reply::Error { .. }), "{reply:?}");
}
fn ack(reply: Reply) -> u64 {
    if let Reply::Ack { offset } = reply {
        offset
    } else {
        panic!("{reply:?}")
    }
}
fn upload(name: &str, size: u64) -> Event {
    Event {
        size,
        ..Event::item("upload", name)
    }
}
fn chunk(b: &[u8], size: u64) -> Event {
    Event {
        size,
        value: STANDARD.encode(b),
        ..Event::new("write")
    }
}

#[test]
fn names_stay_in_volume() {
    let (_tmp, _d, mut s) = setup();
    for name in [
        "",
        ".",
        "..",
        "../x",
        r"C:\test",
        r"\\host\x",
        "x:y",
        "a/b",
        "NUL.txt",
        "CON",
        "COM1.log",
        "LPT²",
        "CONIN$",
        "a.",
        "a ",
        "a\nb",
    ] {
        error(s.handle(Event::new("mkdir").with(name)));
        error(s.handle(upload(name, 0)));
    }
    assert_eq!(view(s.handle(Event::new("mkdir").with("障子"))).total, 1);
}

#[test]
fn files_clipboard_trash_and_restore() {
    let (tmp, _d, mut s) = setup();
    let root = tmp.path().join("Files");
    fs::write(root.join("a.txt"), "東京").unwrap();
    view(s.handle(Event::new("mkdir").with("folder")));
    view(s.handle(Event::item("copy", "a.txt")));
    error(s.handle(Event::new("paste")));
    view(s.handle(Event::item("open", "folder")));
    view(s.handle(Event::new("paste")));
    assert!(
        matches!(s.handle(Event::item("open","a.txt")),Reply::Preview{text,..} if text=="東京")
    );
    view(s.handle(Event::item("rename", "a.txt").with("b.txt")));
    view(s.handle(Event::item("cut", "b.txt")));
    view(s.handle(Event::new("root")));
    view(s.handle(Event::new("paste")));
    error(s.handle(Event::item("rename", "b.txt").with("a.txt")));
    view(s.handle(Event::item("trash", "b.txt")));
    assert!(!root.join("b.txt").exists());
    view(s.handle(Event::new("bin")));
    view(s.handle(Event::item("restore", "b.txt")));
    assert_eq!(fs::read_to_string(root.join("b.txt")).unwrap(), "東京");
}
#[test]
fn pagination_search_and_missing_folder_recovery() {
    let (tmp, _d, mut s) = setup();
    let root = tmp.path().join("Files");
    for n in 0..70 {
        fs::write(root.join(format!("note{n:02}")), []).unwrap();
    }
    assert_eq!(view(s.handle(Event::new("hello"))).rows.len(), PAGE);
    assert_eq!(view(s.handle(Event::new("next"))).rows.len(), 6);
    assert_eq!(view(s.handle(Event::new("search").with("NOTE5"))).total, 10);
    fs::create_dir(root.join("temp")).unwrap();
    view(s.handle(Event::item("open", "temp")));
    fs::remove_dir(root.join("temp")).unwrap();
    assert_eq!(view(s.handle(Event::new("refresh"))).path, "SSD");
}
#[test]
fn volume_policy_shared_by_displays() {
    let (_tmp, d, mut a) = setup();
    let mut b = Session::new(d);
    view(a.handle(Event::new("protect")));
    error(b.handle(upload("x", 0)));
    error(b.handle(Event::new("mkdir").with("x")));
    view(b.handle(Event::new("protect")));
    ack(a.handle(upload("x", 42)));
    error(b.handle(Event::new("eject")));
    error(b.handle(Event::new("protect")));
    drop(a);
    assert!(!view(b.handle(Event::new("eject"))).disk.mounted);
    error(b.handle(Event::new("mkdir").with("x")));
    assert!(view(b.handle(Event::new("mount"))).disk.mounted);
}
#[test]
fn interrupted_and_corrupt_uploads_are_never_published() {
    let (tmp, _d, mut s) = setup();
    for e in [
        Event::new("finish"),
        chunk(b"abc", 9),
        chunk(b"abcd", 0),
        Event::new("cancel"),
        Event::new("finish").with("bad"),
    ] {
        ack(s.handle(upload("x", 3)));
        if e.value == "bad" {
            ack(s.handle(chunk(b"abc", 0)));
        }
        let cancel = e.op == "cancel";
        let reply = s.handle(e);
        if !cancel {
            error(reply);
        }
        assert!(!tmp.path().join("Files/x").exists());
        assert_eq!(fs::read_dir(tmp.path().join("Staging")).unwrap().count(), 0);
    }
    ack(s.handle(upload("x", 12)));
    ack(s.handle(chunk(b"abc", 0)));
    drop(s);
    assert_eq!(fs::read_dir(tmp.path().join("Staging")).unwrap().count(), 0);
}
#[test]
fn competing_uploads_never_overwrite() {
    let (tmp, d, mut a) = setup();
    let mut b = Session::new(d);
    for s in [&mut a, &mut b] {
        ack(s.handle(upload("file", 1)));
    }
    ack(a.handle(chunk(b"A", 0)));
    ack(b.handle(chunk(b"B", 0)));
    ack(a.handle(Event::new("finish")));
    error(b.handle(Event::new("finish")));
    assert_eq!(fs::read(tmp.path().join("Files/file")).unwrap(), b"A");
}
#[test]
fn scan_survives_disconnect() {
    let (tmp, d, mut s) = setup();
    fs::write(tmp.path().join("Files/one"), b"123").unwrap();
    fs::write(tmp.path().join("Trash/two"), b"4").unwrap();
    view(s.handle(Event::new("scan")));
    drop(s);
    let mut other = Session::new(d);
    for _ in 0..100 {
        let disk = view(other.handle(Event::new("refresh"))).disk;
        if !disk.scanning {
            assert!(disk.scan.contains("4 bytes"));
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("scan timed out");
}
#[test]
fn live_wire_round_trip_and_reconnect() {
    let (_tmp, d, _s) = setup();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || serve(listener, d).unwrap());
    let mut link = Link::connect(port).unwrap();
    assert_eq!(
        view(link.request(&Event::new("hello")).unwrap()).version,
        VERSION
    );
    for size in [0, 2 * CHUNK + 1] {
        let name = format!("sample-{size}");
        let data = (0..size).map(|i| i as u8).collect::<Vec<_>>();
        ack(link.request(&upload(&name, size as u64)).unwrap());
        let mut offset = 0;
        for part in data.chunks(CHUNK) {
            offset = ack(link.request(&chunk(part, offset)).unwrap());
        }
        ack(link.request(&Event::new("finish")).unwrap());
        drop(link);
        link = Link::connect(port).unwrap();
        assert_eq!(
            ack(link.request(&Event::item("download", &name)).unwrap()),
            size as u64
        );
        let mut copy = Vec::new();
        loop {
            let Reply::Chunk { data, done, .. } = link.request(&Event::new("read")).unwrap() else {
                panic!()
            };
            copy.extend(STANDARD.decode(data).unwrap());
            if done {
                break;
            }
        }
        assert_eq!(copy, data);
    }
}
#[test]
fn rejects_foreign_origins() {
    use tungstenite::client::IntoClientRequest;
    let (_tmp, d, _s) = setup();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || serve(listener, d).unwrap());
    let mut req = format!("ws://{addr}/shoji/v1")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("Origin", "https://foreign.invalid".parse().unwrap());
    assert!(
        matches!(tungstenite::connect(req),Err(tungstenite::Error::Http(r)) if r.status()==403)
    );
}

#[test]
fn measure_snapshot_budget() {
    let (tmp, _, mut s) = setup();
    let dir = tmp.path().join("Files");
    for count in 0..=PAGE {
        if count > 0 {
            fs::write(dir.join(format!("sample-{count:03}.txt")), b"Hello").unwrap();
        }
        if [0, 4, 64].contains(&count) {
            let reply = s.handle(Event::new("refresh"));
            let bytes = serde_json::to_vec(&reply).unwrap().len();
            let rows = serde_json::to_vec(&view(reply).rows).unwrap().len();
            println!("{count} rows -> {bytes} byte view, {rows} byte rows");
            assert!(bytes < 8192);
        }
    }
}
