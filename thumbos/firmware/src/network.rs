//! The SD card must remain usable during association and with Wi-Fi offline.
use esp_idf_sys as sys;
use std::{
    ffi::CString,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    os::fd::AsRawFd,
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::Duration,
};

static ADDRESS: AtomicU32 = AtomicU32::new(0);

pub fn address() -> String {
    Ipv4Addr::from(ADDRESS.load(Ordering::Relaxed).to_ne_bytes()).to_string()
}

pub fn start(rack: crate::media::Rack, flash: crate::storage::Shared) {
    let ssid = include_str!(concat!(env!("OUT_DIR"), "/SSID"));
    let password = include_str!(concat!(env!("OUT_DIR"), "/PASSWORD"));
    if ssid.is_empty() || password.is_empty() {
        return;
    }
    thread::Builder::new()
        .stack_size(32768)
        .spawn(move || {
            let (Ok(ssid), Ok(password)) = (CString::new(ssid), CString::new(password)) else {
                return;
            };
            let init = unsafe { sys::thumb_wifi_start(ssid.as_ptr(), password.as_ptr()) };
            if init != 0 {
                println!("Media Wi-Fi unavailable ({init})");
                return;
            }
            let Ok(listener) = TcpListener::bind(("0.0.0.0", 8443)) else {
                return;
            };
            if listener.set_nonblocking(true).is_err() {
                return;
            }
            // Keep three workers alive across requests. A rendezvous channel
            // bounds demand without allocating another stack per connection.
            let (tx, rx) = std::sync::mpsc::sync_channel::<TcpStream>(0);
            let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
            let devices = std::sync::Arc::new(std::sync::Mutex::new(crate::pair::Registry::open(
                std::path::Path::new("/ssd/Devices"),
            )));
            for _ in 0..3 {
                let db = devices.clone();
                let card = rack.clone();
                let flash = flash.clone();
                let work = rx.clone();
                let _ = thread::Builder::new().stack_size(49152).spawn(move || {
                    loop {
                        let next = work.lock().unwrap().recv();
                        let Ok(socket) = next else { break };
                        if let Ok(mut tls) = Tls::accept(socket) {
                            let _ = route(&mut tls, &card, &flash, &db);
                        }
                    }
                });
            }
            drop(rx);
            loop {
                ADDRESS.store(unsafe { sys::thumb_ip() }, Ordering::Relaxed);
                if let Ok((socket, _)) = listener.accept() {
                    if tx.send(socket).is_err() {
                        return;
                    }
                } else {
                    thread::sleep(Duration::from_millis(10));
                }
            }
        })
        .expect("Wi-Fi task");
}

macro_rules! token {
    ($key:literal) => {
        include_str!(concat!("../../.local/media/", $key, ".token")).trim()
    };
}
fn route(
    tls: &mut Tls,
    rack: &crate::media::Rack,
    flash: &crate::storage::Shared,
    devices: &std::sync::Mutex<crate::pair::Registry>,
) -> io::Result<()> {
    let mut input = BufReader::with_capacity(8192, tls);
    // Bounded, opt-in keep-alive. A new request must authenticate independently.
    for turn in 0..8 {
        if turn > 0 {
            input
                .get_ref()
                ._tcp
                .set_read_timeout(Some(Duration::from_secs(2)))?;
        }
        let raw = crate::media::read_header(&mut input)?;
        let first = raw.lines().next().unwrap_or_default();
        let path = first.split_whitespace().nth(1).unwrap_or_default();
        if first.starts_with("GET ")
            && (path.starts_with("/.well-known/") || path.starts_with("/shoji/info"))
        {
            let mut id = [0u8; 6];
            if unsafe { sys::esp_efuse_mac_get_default(id.as_mut_ptr()) } != 0 {
                return Err(io::Error::other("Cannot read board identity"));
            }
            let mac = id
                .iter()
                .map(|v| format!("{v:02x}"))
                .collect::<Vec<_>>()
                .join(":");
            if let Some(doc) = crate::catalog::document(path, &mac, crate::uptime_ms()) {
                let body = serde_json::to_vec(&doc)?;
                crate::media::headers(
                    input.get_mut(),
                    "200 OK",
                    "application/json",
                    body.len() as u64,
                    "",
                )?;
                return input.get_mut().write_all(&body);
            }
        }
        if path == "/maintenance" {
            return crate::maintenance::serve(&mut input, &raw, flash, rack, token!("owner"));
        }
        if path == "/pair" || path == "/devices" || path.starts_with("/devices/") {
            return crate::pair::serve(&mut input, &raw, devices, token!("owner"), || unsafe {
                sys::esp_random()
            });
        }
        let mut delegated = String::new();
        let role = crate::pair::session(devices, &raw);
        // A device cookie may only substitute a file or player grant. Neither
        // uploader nor owner nor the native bridge accepts a device cookie.
        if let Some(role) = role.as_deref() {
            use base64::{Engine, engine::general_purpose::STANDARD};
            let user = if path.starts_with("/api/v1/") {
                match role {
                    "sd" | "matt" => Some(("sd", token!("sd"))),
                    "sd-edit" | "matt-edit" => Some(("sd-edit", token!("sd-edit"))),
                    "flash" => Some(("flash", token!("flash"))),
                    "flash-edit" => Some(("flash-edit", token!("flash-edit"))),
                    _ => None,
                }
            } else if path == "/" || path == "/api/media" || path.starts_with("/video/") {
                match role {
                    "matt" | "matt-edit" => Some(("matt", token!("matt"))),
                    "viewer" => Some(("viewer", token!("read"))),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((name, key)) = user {
                for line in raw.lines() {
                    if line.is_empty() {
                        break;
                    }
                    if !line
                        .split_once(':')
                        .is_some_and(|(k, _)| k.eq_ignore_ascii_case("Authorization"))
                    {
                        delegated.push_str(line);
                        delegated.push_str("\r\n");
                    }
                }
                delegated.push_str(&format!(
                    "Authorization: Basic {}\r\n\r\n",
                    STANDARD.encode(format!("{name}:{key}"))
                ));
            } else if path.starts_with("/api/v1/")
                || path == "/"
                || path == "/api/media"
                || path.starts_with("/video/")
            {
                return crate::media::headers(
                    input.get_mut(),
                    "403 Forbidden",
                    "text/plain",
                    0,
                    "",
                );
            }
        }
        let raw = if delegated.is_empty() {
            raw.as_str()
        } else {
            delegated.as_str()
        };
        if path.starts_with("/api/v1/") {
            let files = crate::rest::Network {
                flash,
                sd: rack,
                keys: [
                    token!("sd"),
                    token!("sd-edit"),
                    token!("flash"),
                    token!("flash-edit"),
                ],
            };
            if files.serve_next(&mut input, raw, turn < 7)? {
                continue;
            }
            return Ok(());
        }
        if path == "/shoji/v1" {
            let secret = token!("shoji");
            if secret.is_empty()
                || first != "GET /shoji/v1 HTTP/1.1"
                || !raw.lines().any(|line| {
                    crate::media::valid_key(line, &format!("Authorization: Bearer {secret}"))
                })
            {
                return crate::media::headers(
                    input.get_mut(),
                    "401 Unauthorized",
                    "text/plain",
                    0,
                    "",
                );
            }
            return display(input, rack, flash);
        }
        return crate::media::serve_request(
            input,
            &raw,
            rack,
            token!("read"),
            token!("write"),
            [token!("matt"), token!("matt-write")],
        );
    }
    Ok(())
}

// Each authenticated bridge owns its sessions. Losing Wi-Fi drops its
// transfers without resetting displays on the USB wire.
fn display(
    mut input: BufReader<&mut Tls>,
    rack: &crate::media::Rack,
    flash: &crate::storage::Shared,
) -> io::Result<()> {
    use crate::protocol::{Event, Reply};
    use std::sync::atomic::AtomicBool;
    static IN_USE: AtomicBool = AtomicBool::new(false);
    if IN_USE.swap(true, Ordering::AcqRel) {
        return crate::media::headers(
            input.get_mut(),
            "503 Service Unavailable",
            "text/plain",
            0,
            "",
        );
    }
    struct Release;
    impl Drop for Release {
        fn drop(&mut self) {
            IN_USE.store(false, Ordering::Release);
        }
    }
    let _lease = Release;
    input
        .get_mut()
        ._tcp
        .set_read_timeout(Some(Duration::from_secs(100)))?;
    input.get_mut().write_all(
        b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: shoji/1\r\n\r\n",
    )?;
    let mut sessions = std::collections::HashMap::new();
    loop {
        let mut line = Vec::new();
        if (&mut input).take(100 * 1024).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if !line.ends_with(b"\n") {
            return Err(io::Error::other("Oversized display frame"));
        }
        let Some(payload) = line.strip_prefix(b"SH1 ") else {
            continue;
        };
        let (seq, id, mut event) =
            serde_json::from_slice::<(u32, u32, Event)>(payload).map_err(io::Error::other)?;
        let mut reply = if matches!(event.op.as_str(), "protect" | "mount" | "eject") {
            Reply::Error {
                message: "Use USB for drive administration.".into(),
            }
        } else {
            if event.op == "volume_sd" {
                event.op = "select_sd".into();
            }
            crate::execute(&mut sessions, flash, &mut rack.lock().unwrap(), id, event)
        };
        if let Reply::View(v) = &mut reply {
            v.title.push_str("  •  Wi-Fi");
            v.actions
                .retain(|a| !matches!(a.op.as_str(), "protect" | "mount" | "eject"));
            for a in &mut v.actions {
                if a.op == "volume_sd" && a.label.starts_with("Mount") {
                    a.enabled = false;
                    a.label = "SD offline".into();
                }
            }
        }
        let mut frame = format!("SH1 {seq} ").into_bytes();
        serde_json::to_writer(&mut frame, &reply).map_err(io::Error::other)?;
        frame.push(b'\n');
        input.get_mut().write_all(&frame)?;
    }
}

struct Tls {
    raw: *mut sys::esp_tls_t,
    _tcp: TcpStream,
}
impl Tls {
    fn accept(socket: TcpStream) -> io::Result<Self> {
        socket.set_nodelay(true)?;
        socket.set_read_timeout(Some(Duration::from_secs(15)))?;
        socket.set_write_timeout(Some(Duration::from_secs(15)))?;
        let cert = include_bytes!("../../.local/media/cert.der");
        let key = include_bytes!("../../.local/media/key.der");
        let mut cfg = sys::esp_tls_cfg_server_t::default();
        cfg.__bindgen_anon_3.servercert_buf = cert.as_ptr();
        cfg.__bindgen_anon_4.servercert_bytes = cert.len() as _;
        cfg.__bindgen_anon_5.serverkey_buf = key.as_ptr();
        cfg.__bindgen_anon_6.serverkey_bytes = key.len() as _;
        let raw = unsafe { sys::esp_tls_init() };
        if raw.is_null() {
            return Err(io::Error::other("TLS allocation"));
        }
        let tls = Self { raw, _tcp: socket };
        if unsafe { sys::esp_tls_server_session_create(&mut cfg, tls._tcp.as_raw_fd(), raw) } != 0 {
            return Err(io::Error::other("TLS handshake"));
        }
        Ok(tls)
    }
}
impl Drop for Tls {
    fn drop(&mut self) {
        unsafe { sys::esp_tls_server_session_delete(self.raw) }
    }
}
impl Read for Tls {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = unsafe { sys::esp_tls_conn_read(self.raw, b.as_mut_ptr().cast(), b.len()) };
        usize::try_from(n).map_err(|_| io::Error::other("TLS read"))
    }
}
impl Write for Tls {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = unsafe { sys::esp_tls_conn_write(self.raw, b.as_ptr().cast(), b.len().min(16384)) };
        usize::try_from(n).map_err(|_| io::Error::other("TLS write"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
