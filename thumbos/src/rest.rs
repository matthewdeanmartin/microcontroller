//! The loopback and authenticated Wi-Fi resource API uses a fresh application session per request.
//! No host paths or raw Shoji commands are accepted.
use crate::{
    app::Session,
    protocol::{CHUNK, Event, Reply, View},
    storage::valid,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{self, BufReader, Read, Write},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub trait Backend {
    fn busy(&self) -> bool;
    fn dispatch(&mut self, event: Event) -> Result<Reply>;
}

impl Backend for Session {
    fn busy(&self) -> bool {
        Session::busy(self)
    }
    fn dispatch(&mut self, event: Event) -> Result<Reply> {
        Ok(self.handle(event))
    }
}

pub struct Network<'a> {
    pub flash: &'a crate::storage::Shared,
    pub sd: &'a crate::media::Rack,
    pub keys: [&'a str; 4],
}
impl Network<'_> {
    fn authorize(&self, auth: &str) -> Option<(&'static str, bool)> {
        for ((user, volume, write), key) in [
            ("sd", "sd", false),
            ("sd-edit", "sd", true),
            ("flash", "flash", false),
            ("flash-edit", "flash", true),
        ]
        .into_iter()
        .zip(self.keys)
        {
            if !key.is_empty()
                && crate::media::valid_key(
                    auth,
                    &format!("Basic {}", STANDARD.encode(format!("{user}:{key}"))),
                )
            {
                return Some((volume, write));
            }
        }
        None
    }
    pub fn serve(&self, input: BufReader<&mut (impl Read + Write)>, raw: &str) -> io::Result<()> {
        self.serve_next(&mut { input }, raw, false).map(|_| ())
    }
    pub fn serve_next(
        &self,
        input: &mut BufReader<&mut (impl Read + Write)>,
        raw: &str,
        reuse: bool,
    ) -> io::Result<bool> {
        respond(
            input,
            raw,
            Some(self),
            "chonkster.local:8443",
            true,
            reuse,
            |volume| {
                let drive = if volume == "sd" {
                    self.sd
                        .lock()
                        .unwrap()
                        .clone()
                        .ok_or(("409 Conflict", "SD card offline.".into()))?
                } else {
                    self.flash.clone()
                };
                Ok(Session::new(drive))
            },
        )
    }
}

type Failure = (&'static str, String);
type Response<T> = std::result::Result<T, Failure>;
fn bad(msg: &str) -> Failure {
    ("400 Bad Request", msg.into())
}
fn missing() -> Failure {
    ("404 Not Found", "No such resource".into())
}
fn gateway() -> Failure {
    ("502 Bad Gateway", "File Manager unavailable".into())
}
fn link(_: io::Error) -> Failure {
    bad("Incomplete request")
}
fn call(b: &mut impl Backend, e: Event) -> Response<Reply> {
    match b.dispatch(e).map_err(|_| gateway())? {
        Reply::Error { message } => {
            let status = if message.contains("not find") || message.contains("No such file") {
                "404 Not Found"
            } else if message.contains("write protected") {
                "403 Forbidden"
            } else if message.contains("space") {
                "507 Insufficient Storage"
            } else if message.contains("busy") || message.contains("slots") {
                "503 Service Unavailable"
            } else {
                "409 Conflict"
            };
            Err((status, message))
        }
        r => Ok(r),
    }
}
fn view(b: &mut impl Backend, e: Event) -> Response<Box<View>> {
    match call(b, e)? {
        Reply::View(v) => Ok(v),
        Reply::Preview { .. } => Err(bad("Expected a directory")),
        _ => Err(gateway()),
    }
}
fn ack(b: &mut impl Backend, e: Event) -> Response<u64> {
    match call(b, e)? {
        Reply::Ack { offset } => Ok(offset),
        _ => Err(gateway()),
    }
}

fn headers(s: &mut impl Write, status: &str, kind: &str, len: u64, reuse: bool) -> io::Result<()> {
    let mode = if reuse { "keep-alive" } else { "close" };
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Length: {len}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nConnection: {mode}\r\n\r\n"
    )
}
#[cfg(not(target_os = "espidf"))]
pub fn serve<B: Backend>(
    mut s: std::net::TcpStream,
    board: bool,
    create: impl FnOnce() -> B,
) -> Result<()> {
    use std::io::BufRead;
    let host = s.local_addr()?.to_string();
    let mut input = BufReader::new(&mut s);
    let mut raw = Vec::new();
    let mut limited = (&mut input).take(16384);
    while !raw.ends_with(b"\r\n\r\n") {
        if limited.read_until(b'\n', &mut raw)? == 0 {
            return Err("Invalid headers".into());
        }
    }
    let raw = std::str::from_utf8(&raw)?;
    respond(&mut input, raw, None, &host, board, false, |_| Ok(create()))?;
    Ok(())
}
fn respond<B: Backend>(
    input: &mut BufReader<&mut (impl Read + Write)>,
    raw: &str,
    network: Option<&Network>,
    host: &str,
    board: bool,
    reuse: bool,
    create: impl FnOnce(&str) -> Response<B>,
) -> io::Result<bool> {
    let mut state = Delivery {
        started: false,
        reuse,
    };
    let reply = dispatch(
        input,
        raw.as_bytes(),
        network,
        host,
        board,
        create,
        &mut state,
    );
    state.reuse &= reply.is_ok();
    if !state.started {
        let s = input.get_mut();
        let (status, value) =
            reply.unwrap_or_else(|(status, error)| (status, json!({"error":error})));
        if status == "401 Unauthorized" {
            crate::media::headers(
                s,
                status,
                "text/plain",
                0,
                "WWW-Authenticate: Basic realm=\"Chonkster Files\"\r\n",
            )?;
            return Ok(false);
        }
        let bytes = serde_json::to_vec(&value)?;
        headers(
            s,
            status,
            "application/json",
            bytes.len() as u64,
            state.reuse,
        )?;
        s.write_all(&bytes)?;
    }
    Ok(state.reuse)
}
struct Delivery {
    started: bool,
    reuse: bool,
}
type Output = (&'static str, Value);
fn dispatch<B: Backend>(
    input: &mut BufReader<&mut (impl Read + Write)>,
    raw: &[u8],
    network: Option<&Network>,
    host: &str,
    board: bool,
    create: impl FnOnce(&str) -> Response<B>,
    state: &mut Delivery,
) -> Response<Output> {
    let mut fields = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut fields);
    if !req.parse(raw).is_ok_and(|v| v.is_complete()) {
        return Err(bad("Malformed request"));
    }
    let method = req.method.unwrap_or("");
    let mut headers_by_name = HashMap::new();
    for h in req.headers.iter() {
        let value = std::str::from_utf8(h.value).map_err(|_| bad("Invalid header"))?;
        if headers_by_name
            .insert(h.name.to_ascii_lowercase(), value)
            .is_some()
        {
            return Err(bad("Duplicate header"));
        }
    }
    let h = |name: &str| headers_by_name.get(name).copied();
    if h("host") != Some(host)
        || h("origin").is_some_and(|o| {
            o != format!(
                "{}://{host}",
                if network.is_some() { "https" } else { "http" }
            )
        })
        || h("sec-fetch-site").is_some_and(|v| !matches!(v, "none" | "same-origin"))
        || (method != "GET" && h("x-thumbos") != Some("1"))
    {
        return Err((
            "403 Forbidden",
            "Invalid origin or missing X-ThumbOS: 1 for changes".into(),
        ));
    }
    if h("transfer-encoding").is_some() || h("expect").is_some() {
        return Err(bad("Use Content-Length without Expect"));
    }
    let len = h("content-length")
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| bad("Invalid length"))?;
    state.reuse &= method == "GET"
        && req.version == Some(1)
        && len == 0
        && h("x-thumbos-session") == Some("reuse")
        && h("connection").is_none_or(|v| v.eq_ignore_ascii_case("keep-alive"));
    let url = req.path.unwrap_or("");
    let (route, query) = url.split_once('?').unwrap_or((url, ""));
    let route = route.strip_prefix("/api/v1/").ok_or_else(missing)?;
    let (volume, resource) = route.split_once('/').unwrap_or((route, ""));
    if let Some(net) = network {
        let (scope, write) = net
            .authorize(h("authorization").unwrap_or(""))
            .ok_or(("401 Unauthorized", "Sign in".into()))?;
        if route.is_empty() && method == "GET" {
            let html = include_str!("files.html")
                .replace("@VOLUME@", scope)
                .replace("@WRITE@", if write { "true" } else { "false" });
            state.started = true;
            state.reuse = false;
            crate::media::html(input.get_mut(), false, html.as_bytes()).map_err(link)?;
            return Ok(("200 OK", Value::Null));
        }
        if volume != scope
            || (method != "GET" && !write)
            || matches!(resource, "mount" | "eject" | "protection" | "scan")
        {
            return Err((
                "403 Forbidden",
                "This grant does not allow this operation.".into(),
            ));
        }
    }
    if len != 0 && (method, resource) != ("PUT", "files") {
        return Err(bad("Unexpected body"));
    }
    let mut params = HashMap::new();
    for pair in query.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| bad("Expected key=value"))?;
        let allowed = match (method, resource) {
            ("GET", "folders" | "trash") => matches!(k, "path" | "q" | "page"),
            ("POST", "rename") => matches!(k, "path" | "name"),
            ("GET" | "PUT", "files") | ("POST", "folders" | "trash" | "restore") => k == "path",
            ("POST", "timer") => matches!(k, "action" | "seconds"),
            ("PUT", "protection") => k == "enabled",
            _ => false,
        };
        let value = percent_encoding::percent_decode_str(&v.replace('+', " "))
            .decode_utf8()
            .map_err(|_| bad("Invalid UTF-8"))?
            .into_owned();
        if !allowed || params.insert(k, value).is_some() {
            return Err(bad("Unexpected parameter"));
        }
    }
    let param = |k: &str| params.get(k).map(String::as_str).unwrap_or("");
    let path = param("path");
    let mut parts = if path.is_empty() {
        vec![]
    } else {
        path.split('/').collect::<Vec<_>>()
    };
    if parts.len() > 32 || parts.iter().any(|n| valid(n).is_err()) {
        return Err(bad("Invalid relative path"));
    }
    let listing = method == "GET" && matches!(resource, "folders" | "trash");
    let item = if listing {
        ""
    } else {
        parts.pop().unwrap_or("")
    };
    #[cfg(target_os = "espidf")]
    if network.is_some()
        && (method, volume, resource) == ("GET", "flash", "resources")
        && path.is_empty()
    {
        return Ok(("200 OK", crate::resources()));
    }
    #[cfg(target_os = "espidf")]
    if network.is_some()
        && (volume, resource) == ("flash", "timer")
        && matches!(method, "GET" | "POST")
    {
        let action = if method == "GET" {
            "status"
        } else {
            param("action")
        };
        let value = param("seconds").parse().unwrap_or_default();
        return Ok(("200 OK", crate::timer_request(action, value).map_err(bad)?));
    }
    let mut b = create(volume)?;
    let mut v = view(&mut b, Event::new("hello"))?;
    if network.is_none() {
        match volume {
            "resources" if board && method == "GET" && resource.is_empty() => {
                let Reply::Preview { text, .. } = call(&mut b, Event::new("resources"))? else {
                    return Err(gateway());
                };
                return Ok((
                    "200 OK",
                    serde_json::from_str(&text).map_err(|_| gateway())?,
                ));
            }
            "sd" if board => {
                let mounting = method == "POST" && resource == "mount";
                v = view(
                    &mut b,
                    Event::new(if mounting { "volume_sd" } else { "select_sd" }),
                )?;
                if !v.disk.sd {
                    return Err(gateway());
                }
                if mounting {
                    return Ok(("200 OK", json!(v.disk)));
                }
            }
            "flash" => {}
            _ => return Err(missing()),
        }
    }
    if resource.is_empty() && method == "GET" {
        return Ok(("200 OK", json!(v.disk)));
    }
    if matches!(
        (method, resource),
        ("POST", "mount" | "eject" | "scan") | ("PUT", "protection")
    ) {
        let e = if resource == "protection" {
            Event::new("protect").with(match param("enabled") {
                "true" => "on",
                "false" => "off",
                _ => return Err(bad("Specify enabled=true or false")),
            })
        } else {
            Event::new(resource)
        };
        return Ok(("200 OK", json!(view(&mut b, e)?.disk)));
    }
    if !v.disk.mounted {
        return Err(("409 Conflict", "Volume ejected".into()));
    }
    if resource == "restore" || (listing && resource == "trash") {
        if !parts.is_empty() {
            return Err(bad("Trash is flat"));
        }
        v = view(&mut b, Event::new("bin"))?;
    }
    for part in parts {
        v = view(&mut b, Event::item("open", part))?;
    }
    if listing {
        if !param("q").is_empty() {
            v = view(&mut b, Event::new("search").with(param("q")))?;
        }
        if let Some(p) = params.get("page") {
            let page = p.parse::<usize>().map_err(|_| bad("Invalid page"))?;
            if page > v.total.saturating_sub(1) / crate::protocol::PAGE {
                return Err(missing());
            }
            for _ in 0..page {
                v = view(&mut b, Event::new("next"))?;
            }
        }
        return Ok((
            "200 OK",
            json!({"path":path,"page":v.page,"total":v.total,"entries":v.rows}),
        ));
    }
    if item.is_empty() {
        return Err(bad("Missing path"));
    }
    match (method, resource) {
        ("POST", "folders" | "rename" | "trash" | "restore") => {
            let event = match resource {
                "folders" => Event::new("mkdir").with(item),
                "rename" => {
                    valid(param("name")).map_err(|_| bad("Invalid name"))?;
                    Event::item("rename", item).with(param("name"))
                }
                _ => Event::item(resource, item),
            };
            let result = view(&mut b, event)?;
            Ok((
                if resource == "folders" {
                    "201 Created"
                } else {
                    "200 OK"
                },
                json!({"status":result.status}),
            ))
        }
        ("PUT", "files") => {
            if len > i32::MAX as u64 {
                return Err((
                    "413 Content Too Large",
                    "Upload limit is 2147483647 bytes.".into(),
                ));
            }
            if h("content-length").is_none() {
                return Err(("411 Length Required", "Supply Content-Length".into()));
            }
            let expected = h("x-sha256");
            let upload = if let Some(prior) = h("x-previous-sha256") {
                if expected.is_none() || len > 65536 {
                    return Err(bad("Revisions require a checksum and at most 64 KiB"));
                }
                Event::item("revise", item).with(prior)
            } else {
                Event::item("upload", item)
            };
            if ack(
                &mut b,
                Event {
                    size: len,
                    ..upload
                },
            )? != 0
            {
                return Err(gateway());
            }
            let mut hash = Sha256::new();
            let mut pos = 0;
            let mut buf = vec![0; CHUNK];
            while pos < len {
                let bytes = &mut buf[..(len - pos).min(CHUNK as u64) as usize];
                input.read_exact(bytes).map_err(link)?;
                hash.update(&*bytes);
                let next = ack(
                    &mut b,
                    Event {
                        size: pos,
                        value: STANDARD.encode(&*bytes),
                        ..Event::new("write")
                    },
                )?;
                pos += bytes.len() as u64;
                if next != pos {
                    return Err(gateway());
                }
            }
            let digest = format!("{:x}", hash.finalize());
            if expected.is_some_and(|v| !v.eq_ignore_ascii_case(&digest)) {
                return Err(("422 Unprocessable Content", "SHA-256 mismatch".into()));
            }
            if ack(&mut b, Event::new("finish").with(&digest))? != len {
                return Err(gateway());
            }
            Ok(("201 Created", json!({"bytes":len,"sha256":digest})))
        }
        ("GET", "files") => {
            let size = ack(&mut b, Event::item("download", item))?;
            let s = input.get_mut();
            state.started = true;
            headers(s, "200 OK", "application/octet-stream", size, state.reuse).map_err(link)?;
            let mut pos = 0;
            loop {
                let Reply::Chunk { offset, data, done } = call(&mut b, Event::new("read"))? else {
                    return Err(gateway());
                };
                let bytes = STANDARD.decode(data).map_err(|_| gateway())?;
                pos += bytes.len() as u64;
                if pos != offset
                    || pos > size
                    || done != (pos == size)
                    || (!done && bytes.is_empty())
                {
                    return Err(gateway());
                }
                s.write_all(&bytes).map_err(link)?;
                if done {
                    break;
                }
            }
            Ok(("200 OK", Value::Null))
        }
        _ => Err(missing()),
    }
}
