use super::*;
use reqwest::Method;
use std::time::Instant;
use thumbos::protocol::Event;

#[test]
fn credentials_require_https_or_loopback() {
    for origin in [
        "http://remotestorage.local",
        "https://a.local/login",
        "https://user:pass@a.local",
        "file:///",
    ] {
        assert!(Storage::new(origin.into()).is_err());
    }
}

#[test]
#[ignore = "requires a live remoteStorage server, read-only"]
fn storage_probe() {
    let mut client = Storage::new(origin()).unwrap();
    let status: Value = client
        .send(client.req(Method::GET, "status"))
        .unwrap()
        .json()
        .unwrap();
    println!(
        "Server setup needed: {}. Shoji: {}",
        status["setup_required"], status["shoji"]
    );
    assert_eq!(
        client.req(Method::GET, "shoji/v1").send().unwrap().status(),
        401
    );
    assert_eq!(status["shoji"], VERSION);
}

#[test]
#[ignore = "use make documents-test to create an isolated server"]
fn documents_round_trip() -> Result<()> {
    let base = std::env::var("SHOJI_TEST_URL")?;
    assert!(base.starts_with("http://127.0.0.10:"));
    let mut client = Storage::new(base)?;
    let pass = std::env::var("SHOJI_FIXTURE")?;
    assert!(client.directory("", "", 0).is_err());
    client.handle(Task::Login("alice".into(), pass))?;
    let tmp = tempfile::tempdir()?;
    let name = "Café + 42.txt";
    let input = tmp.path().join(name);
    let out = tmp.path().join("exported.txt");
    std::fs::write(&input, "Shoji on the desktop")?;
    assert!(
        client
            .handle(Task::Put(input.clone(), "../bad".into()))
            .is_err()
    );
    client.handle(Task::Put(input.clone(), name.into()))?;
    assert!(client.handle(Task::Put(input, name.into())).is_err());
    let action = |op| Task::Action(Event::item(op, name));
    assert!(
        matches!(client.handle(action("open"))?,Update::Reply(Reply::Preview{text,..}) if text=="Shoji on the desktop")
    );
    client.handle(Task::Export(name.into(), out.clone()))?;
    assert_eq!(std::fs::read_to_string(&out)?, "Shoji on the desktop");
    assert!(client.handle(Task::Export(name.into(), out)).is_err());
    // A concurrent manager save must invalidate the old delete confirmation.
    let rev = &client.current.as_ref().unwrap().rows[0].revision;
    client.send(
        client
            .document(Method::PUT, name)
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::IF_MATCH, format!("\"{rev}\""))
            .body("changed in manager"),
    )?;
    assert!(client.handle(action("delete")).is_err());
    client.handle(action("refresh"))?;
    assert!(
        matches!(client.handle(action("open"))?,Update::Reply(Reply::Preview{text,..}) if text=="changed in manager")
    );
    client.handle(action("delete"))?;
    assert_eq!(client.current.as_ref().unwrap().total, 0);
    for i in 0..80 {
        client.send(
            client
                .document(Method::PUT, &format!("notes/{i:03}.txt"))
                .header(header::CONTENT_TYPE, "text/plain")
                .header(header::IF_NONE_MATCH, "*")
                .body("abc"),
        )?;
    }
    client.handle(action("refresh"))?;
    client.handle(Task::Action(Event::item("open", "notes")))?;
    assert_eq!(client.current.as_ref().unwrap().rows.len(), 64);
    client.handle(action("next"))?;
    assert_eq!(client.current.as_ref().unwrap().rows.len(), 16);
    client.handle(Task::Action(Event::new("search").with("079")))?;
    assert_eq!(client.current.as_ref().unwrap().total, 1);
    client.handle(action("root"))?;
    for route in ["summary", "shoji/v1", "shoji/v1?path=notes"] {
        let mut samples = Vec::new();
        let mut len = 0;
        for _ in 0..11 {
            let start = Instant::now();
            let bytes = client.send(client.req(Method::GET, route))?.bytes()?;
            let _: Value = serde_json::from_slice(&bytes)?;
            len = bytes.len();
            samples.push(start.elapsed());
        }
        samples.sort();
        println!(
            "{route}  {len} bytes  median {:?} over 11 warm requests",
            samples[5]
        );
    }
    assert!(matches!(
        client.handle(action("logout"))?,
        Update::SignedOut(_)
    ));
    assert!(client.cookie.is_empty() && client.current.is_none());
    assert!(client.directory("", "", 0).is_err());
    Ok(())
}
