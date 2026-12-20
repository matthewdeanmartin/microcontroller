use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
};
use thumbos::{storage::Drive, transport};
struct Api(u16, tempfile::TempDir);
impl Api {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let drive = Drive::create(dir.path()).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || transport::serve(listener, drive).unwrap());
        Self(port, dir)
    }
    fn call(&self, op: &str, resource: &str, h: &str, data: &[u8], expected: u16) -> Vec<u8> {
        let host = format!("127.0.0.1:{}", self.0);
        let mut s = TcpStream::connect(&host).unwrap();
        write!(s,"{op} /api/v1/flash{resource} HTTP/1.1\r\nHost: {host}\r\n{h}Content-Length: {}\r\n\r\n",data.len()).unwrap();
        s.write_all(data).unwrap();
        let mut bytes = Vec::new();
        s.read_to_end(&mut bytes).unwrap();
        let n = bytes.windows(4).position(|b| b == b"\r\n\r\n").unwrap() + 4;
        let header = std::str::from_utf8(&bytes[..n]).unwrap();
        assert!(
            header.starts_with(&format!("HTTP/1.1 {expected} ")),
            "{op} {resource} {header}"
        );
        bytes.split_off(n)
    }
    fn do_request(&self, op: &str, url: &str, expected: u16) -> Vec<u8> {
        self.call(op, url, "X-ThumbOS: 1\r\n", &[], expected)
    }
}
#[test]
fn roundtrip_folders_files_and_trash() {
    let a = Api::start();
    let p = "/files?path=My+Files%2Fx%23y";
    a.do_request("POST", "/folders?path=My+Files", 201);
    let data = vec![83; 110000];
    a.call("PUT", p, "X-ThumbOS: 1\r\n", &data, 201);
    assert_eq!(a.do_request("GET", p, 200), data);
    a.do_request("PUT", p, 409);
    let listed = a.do_request("GET", "/folders?path=My+Files&q=%23&page=0", 200);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&listed).unwrap()["entries"][0]["name"],
        "x#y"
    );
    a.do_request("POST", "/rename?path=My+Files/x%23y&name=renamed", 200);
    a.do_request("POST", "/trash?path=My+Files/renamed", 200);
    a.do_request("GET", "/trash", 200);
    a.do_request("POST", "/restore?path=renamed", 200);
    assert_eq!(a.do_request("GET", "/files?path=renamed", 200), data);
}
#[test]
fn origin_paths_checksums_and_policy() {
    let a = Api::start();
    a.call("POST", "/eject", "", &[], 403);
    a.call("GET", "", "Origin: https://example.org\r\n", &[], 403);
    a.call("GET", "", "Host: other\r\n", &[], 400);
    a.call(
        "PUT",
        "/files?path=z",
        "X-ThumbOS: 1\r\nX-SHA256: bad\r\n",
        b"x",
        422,
    );
    assert!(!a.1.path().join("Files/z").exists());
    for path in [
        "%2e%2e/secret",
        "foo%5Cname",
        "%2Fpath",
        "abc%00",
        "NUL",
        "a//b",
    ] {
        a.do_request("PUT", &format!("/files?path={path}"), 400);
    }
    for _ in 0..2 {
        a.do_request("PUT", "/protection?enabled=true", 200);
    }
    a.do_request("PUT", "/files?path=z", 403);
    a.do_request("PUT", "/protection?enabled=false", 200);
    a.do_request("POST", "/eject", 200);
    a.do_request("GET", "/folders", 409);
    a.do_request("POST", "/mount", 200);
    a.do_request("PUT", "/files?path=z", 201);
    assert!(a.do_request("GET", "/files?path=z", 200).is_empty());
}
