use std::fs;
use thumbos::{
    app::Session,
    protocol::{Event, Reply},
    storage::Drive,
};
fn run(size: usize) {
    let root = tempfile::tempdir().unwrap();
    let a = Drive::create(&root.path().join("a")).unwrap();
    let b = Drive::create(&root.path().join("b")).unwrap();
    let mut s = Session::new(a.clone());
    let payload = vec![91; size];
    let source = root.path().join("a/Files/one");
    let dest = root.path().join("b/Files/one");
    fs::write(&source, &payload).unwrap();
    a.lock().unwrap().read_only = true;
    assert!(matches!(s.copy_to("one", &b), Reply::Ack { offset: 0 }));
    let mut offsets = vec![];
    loop {
        assert!(!dest.exists());
        for d in [&a, &b] {
            let d = d.lock().unwrap();
            assert!(d.idle().is_err() && d.writable().is_err());
        }
        match s.handle(Event::new("copy_step")) {
            Reply::Ack { offset } => offsets.push(offset),
            Reply::View(v) if v.status.contains("verified") => break,
            r => panic!("{r:?}"),
        }
    }
    assert!(offsets.contains(&(size as u64)));
    assert_eq!(fs::read(&dest).unwrap(), payload);
    assert_eq!(fs::read(source).unwrap(), payload);
    assert!(matches!(s.copy_to("one", &b), Reply::Error { .. }));
    assert!(a.lock().unwrap().idle().is_ok() && b.lock().unwrap().idle().is_ok());
}
#[test]
fn verify_before_publication() {
    for size in [0, 1, 16384, 65001] {
        run(size)
    }
}
#[test]
fn cancel_disconnect_and_invalid_targets_release_both_drives() {
    let root = tempfile::tempdir().unwrap();
    let a = Drive::create(&root.path().join("a")).unwrap();
    let b = Drive::create(&root.path().join("b")).unwrap();
    fs::write(root.path().join("a/Files/one"), [1; 39000]).unwrap();
    for op in ["cancel", "disconnect", "bad_event"] {
        let mut s = Session::new(a.clone());
        assert!(matches!(s.copy_to("one", &a), Reply::Error { .. }));
        assert!(matches!(s.copy_to("../one", &b), Reply::Error { .. }));
        b.lock().unwrap().read_only = true;
        assert!(matches!(s.copy_to("one", &b), Reply::Error { .. }));
        b.lock().unwrap().read_only = false;
        assert!(matches!(s.copy_to("one", &b), Reply::Ack { .. }));
        assert!(matches!(
            s.handle(Event::new("copy_step")),
            Reply::Ack { .. }
        ));
        if op != "disconnect" {
            s.handle(Event::new(op));
            assert!(!s.busy());
        }
        drop(s);
        assert!(a.lock().unwrap().idle().is_ok() && b.lock().unwrap().idle().is_ok());
        assert!(!root.path().join("b/Files/one").exists());
        assert_eq!(
            fs::read_dir(root.path().join("b/Staging")).unwrap().count(),
            0
        );
    }
}
#[test]
fn corrupt_staging_is_discarded() {
    let root = tempfile::tempdir().unwrap();
    let a = Drive::create(&root.path().join("a")).unwrap();
    let b = Drive::create(&root.path().join("b")).unwrap();
    fs::write(root.path().join("a/Files/one"), b"good").unwrap();
    let mut s = Session::new(a);
    assert!(matches!(s.copy_to("one", &b), Reply::Ack { .. }));
    assert!(matches!(
        s.handle(Event::new("copy_step")),
        Reply::Ack { offset: 4 }
    ));
    let staged = fs::read_dir(root.path().join("b/Staging"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(staged, b"oops").unwrap();
    assert!(
        matches!(s.handle(Event::new("copy_step")),Reply::Error{message} if message.contains("verification"))
    );
    assert!(!root.path().join("b/Files/one").exists());
}
