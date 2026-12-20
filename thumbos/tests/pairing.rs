//! Run the browser against the firmware's real pairing handler on a temporary store.
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    process::Command,
    sync::Mutex,
    time::Duration,
};
use thumbos::pair;

#[test]
#[ignore = "requires playwright-core on NODE_PATH"]
fn browser_pairing() {
    let directory = tempfile::tempdir().unwrap();
    let db = Mutex::new(pair::Registry::open(directory.path()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut child = Command::new("node")
        .args(["tests/pair.cjs", "--fixture"])
        .env(
            "PAIR_PORT",
            listener.local_addr().unwrap().port().to_string(),
        )
        .spawn()
        .unwrap();
    listener.set_nonblocking(true).unwrap();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            return;
        }
        let Ok((mut socket, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut stream = BufReader::new(&mut socket);
        let mut raw = String::new();
        while stream.read_line(&mut raw).unwrap() > 0 && !raw.ends_with("\r\n\r\n") {}
        pair::serve(&mut stream, &raw, &db, "fixture", || 12345678).unwrap();
    }
}
