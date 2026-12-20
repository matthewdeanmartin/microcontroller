//! Local browser access to a single P4 with a project-specific TLS root.
//! The proxy knows only the read credential. No local media directory fallback.
use crate::{
    protocol::{Event, Reply},
    transport::{Link, Result},
};
use reqwest::{Method, blocking::Client, header};
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub const BASE: &str = "https://chonkster.local:8443";
fn local() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/media")
}
pub fn setting(key: &str) -> Result<String> {
    Ok(fs::read_to_string(local().join(key))?.trim().to_string())
}
pub fn client(ip: IpAddr) -> Result<Client> {
    let ca = reqwest::Certificate::from_pem(&fs::read(local().join("ca.pem"))?)?;
    Ok(Client::builder()
        .no_proxy()
        .tls_certs_only([ca])
        .redirect(reqwest::redirect::Policy::none())
        .resolve("chonkster.local", (ip, 8443).into())
        .http1_only()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(6 * 3600))
        .build()?)
}
fn address(reply: Reply) -> Result<IpAddr> {
    if let Reply::Preview { text, .. } = reply {
        let ip: IpAddr = text.parse()?;
        if !ip.is_unspecified() {
            return Ok(ip);
        }
    }
    Err("Chonkster has no Wi-Fi address yet".into())
}
fn usb_address() -> Result<IpAddr> {
    let bridge = env::var("BOARD_PORT")
        .unwrap_or_else(|_| "3111".into())
        .parse()?;
    if let Ok(mut link) = Link::connect(bridge) {
        link.request(&Event::new("hello"))?;
        return address(link.request(&Event::new("media_status"))?);
    }
    let port=serialport::available_ports()?.into_iter().find(|p|{
        matches!(&p.port_type,serialport::SerialPortType::UsbPort(u) if u.vid==0x1a86&&u.pid==0x55d3&&u.serial_number.as_deref()==Some("5CF7152715"))
    }).ok_or("Connect Chonkster via USB once, or set MEDIA_IP")?;
    let serial = serialport::new(port.port_name, 921600)
        .timeout(Duration::from_secs(4))
        .dtr_on_open(false)
        .open()?;
    let mut wire = BufReader::new(serial);
    let mut call = |seq: u32, op: &str| -> Result<Reply> {
        let msg = serde_json::to_string(&(seq, 0x4d454449u32, Event::new(op)))?;
        write!(wire.get_mut(), "\nSH1 {msg}\n")?;
        let prefix = format!("SH1 {seq} ");
        for _ in 0..16 {
            let mut buf = Vec::new();
            (&mut wire).take(128 * 1024).read_until(b'\n', &mut buf)?;
            if let Some(raw) = buf.strip_prefix(prefix.as_bytes()) {
                return Ok(serde_json::from_slice(raw)?);
            }
        }
        Err("No media status from Chonkster".into())
    };
    if !matches!(call(1,"hello")?,Reply::View(v) if v.disk.on_device) {
        return Err("Chonkster unavailable".into());
    }
    let reply = call(2, "media_status");
    let _ = call(3, "close_link");
    address(reply?)
}
fn verified(ip: IpAddr) -> Result<Client> {
    let c = client(ip)?;
    let r = c
        .head(format!("{BASE}/"))
        .basic_auth("viewer", Some(setting("read.token")?))
        .timeout(Duration::from_secs(12))
        .send()?;
    if r.status() != 200 {
        return Err("Check the media build credentials".into());
    }
    fs::write(local().join("address"), ip.to_string())?;
    Ok(c)
}
fn advertised() -> Option<IpAddr> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};
    let daemon = ServiceDaemon::new().ok()?;
    let endpoint = (|| {
        let events = daemon.browse("_https._tcp.local.").ok()?;
        let until = std::time::Instant::now() + Duration::from_secs(3);
        while let Ok(event) =
            events.recv_timeout(until.saturating_duration_since(std::time::Instant::now()))
        {
            if let ServiceEvent::ServiceResolved(service) = event
                && service
                    .get_hostname()
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case("chonkster.local")
                && service.get_port() == 8443
                && let Some(address) = service
                    .get_addresses_v4()
                    .into_iter()
                    .find(|addr| addr.is_private() || addr.is_link_local())
            {
                return Some(IpAddr::V4(*address));
            }
        }
        None
    })();
    let _ = daemon.shutdown();
    endpoint
}
/// Validate the LAN file service without probing a serial device.
pub fn file_address() -> Result<IpAddr> {
    let check = |ip| -> Result<IpAddr> {
        let c = client(ip)?;
        let r = c
            .get(format!("{BASE}/api/v1/"))
            .timeout(Duration::from_secs(8))
            .send()?;
        if r.status() != 401
            || r.headers()
                .get("www-authenticate")
                .is_none_or(|h| h != "Basic realm=\"Chonkster Files\"")
        {
            return Err("Expected Chonkster's authenticated file endpoint".into());
        }
        fs::write(local().join("address"), ip.to_string())?;
        Ok(ip)
    };
    if let Ok(ip) = env::var("MEDIA_IP") {
        return check(ip.parse()?);
    }
    if let Ok(saved) = setting("address")
        && let Ok(ip) = saved.parse()
        && let Ok(addr) = check(ip)
    {
        return Ok(addr);
    }
    check(
        advertised()
            .ok_or("Chonkster unavailable over Wi-Fi. Set MEDIA_IP if multicast is unavailable.")?,
    )
}

pub fn display_stream() -> Result<native_tls::TlsStream<TcpStream>> {
    let ip = file_address()?;
    let socket = TcpStream::connect_timeout(&(ip, 8443).into(), Duration::from_secs(6))?;
    socket.set_nodelay(true)?;
    socket.set_read_timeout(Some(Duration::from_secs(15)))?;
    socket.set_write_timeout(Some(Duration::from_secs(15)))?;
    let ca = native_tls::Certificate::from_pem(&fs::read(local().join("ca.pem"))?)?;
    let connector = native_tls::TlsConnector::builder()
        .disable_built_in_roots(true)
        .add_root_certificate(ca)
        .build()?;
    let mut tls = connector.connect("chonkster.local", socket)?;
    let token = setting("shoji.token")?;
    write!(
        tls,
        "GET /shoji/v1 HTTP/1.1\r\nHost: chonkster.local:8443\r\nConnection: Upgrade\r\nUpgrade: shoji/1\r\nAuthorization: Bearer {token}\r\n\r\n"
    )?;
    let mut reply = Vec::new();
    for _ in 0..4096 {
        let mut b = [0];
        tls.read_exact(&mut b)?;
        reply.push(b[0]);
        if reply.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    if !reply.starts_with(b"HTTP/1.1 101 ") || !reply.ends_with(b"\r\n\r\n") {
        return Err("Check Shoji credentials and close any other Wi-Fi bridge.".into());
    }
    Ok(tls)
}

pub fn connect() -> Result<Client> {
    if let Ok(ip) = env::var("MEDIA_IP") {
        return verified(ip.parse()?);
    }
    if let Ok(saved) = setting("address")
        && let Ok(ip) = saved.parse()
        && let Ok(c) = verified(ip)
    {
        return Ok(c);
    }
    if let Some(ip) = advertised()
        && let Ok(c) = verified(ip)
    {
        return Ok(c);
    }
    verified(usb_address()?)
}

fn route(path: &str) -> bool {
    matches!(path, "/" | "/api/media")
        || path.strip_prefix("/video/").is_some_and(|id| {
            !id.is_empty()
                && id.len() < 1400
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
}

fn proxy(mut socket: TcpStream, client: Client, token: &str, restricted: bool) -> Result<()> {
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(15)))?;
    let host = socket.local_addr()?.to_string();
    let mut input = BufReader::new((&socket).take(16384));
    let mut request = String::new();
    while !request.ends_with("\r\n\r\n") {
        if input.read_line(&mut request)? == 0 {
            return Ok(());
        }
    }
    let mut line = request
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let method = line.next().unwrap_or("");
    let path = line.next().unwrap_or("");
    let header = |name: &str| {
        request
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
    };
    if !matches!(method, "GET" | "HEAD")
        || !route(path)
        || header("Host") != Some(&host)
        || header("Origin").is_some_and(|o| o != format!("http://{host}"))
        || header("Sec-Fetch-Site").is_some_and(|v| !matches!(v, "none" | "same-origin"))
    {
        socket.write_all(
            b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
        return Ok(());
    }
    // Bundle the same player locally for the Windows title-selection shortcut.
    // The index and every media byte must come from the authenticated P4.
    if path == "/" {
        crate::media::player_page(&mut socket, method == "HEAD", restricted)?;
        return Ok(());
    }
    let mut req = client
        .request(
            Method::from_bytes(method.as_bytes())?,
            format!("{BASE}{path}"),
        )
        .basic_auth(if restricted { "matt" } else { "viewer" }, Some(token));
    if let Some(range) = header("Range") {
        req = req.header(header::RANGE, range);
    }
    let Ok(mut r) = req.send() else {
        socket.write_all(
            b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
        return Ok(());
    };
    write!(socket, "HTTP/1.1 {}\r\nConnection: close\r\n", r.status())?;
    for name in [
        "content-length",
        "content-type",
        "content-range",
        "accept-ranges",
        "cache-control",
        "content-security-policy",
        "referrer-policy",
        "cross-origin-resource-policy",
        "x-content-type-options",
    ] {
        if let Some(v) = r.headers().get(name) {
            write!(socket, "{name}: {}\r\n", v.to_str()?)?;
        }
    }
    socket.write_all(b"\r\n")?;
    if method != "HEAD" {
        io::copy(&mut r, &mut socket)?;
    }
    Ok(())
}
pub fn launch_library(port: u16, restricted: bool) -> Result<String> {
    let token = setting(if restricted {
        "matt.token"
    } else {
        "read.token"
    })?;
    let client = connect()?;
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let url = format!("http://{}/", listener.local_addr()?);
    thread::spawn(move || {
        let limit = std::sync::Arc::new(());
        for socket in listener.incoming().flatten() {
            if std::sync::Arc::strong_count(&limit) > 8 {
                continue;
            }
            let guard = limit.clone();
            let token = token.clone();
            let c = client.clone();
            thread::spawn(move || {
                let _guard = guard;
                let _ = proxy(socket, c, &token, restricted);
            });
        }
    });
    Ok(url)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Chonkster on household Wi-Fi"]
    fn live_media_discovery() {
        let ip = advertised().expect("No Chonkster mDNS response");
        let client = verified(ip).unwrap();
        let url = format!("{BASE}/api/media");
        assert_eq!(client.get(&url).send().unwrap().status(), 401);
        let data: Vec<crate::media::Entry> = client
            .get(url)
            .basic_auth("matt", Some(setting("matt.token").unwrap()))
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .unwrap();
        println!(
            "Found {} video(s) via mDNS and authenticated TLS",
            data.len()
        );
    }
    #[test]
    fn relay_is_read_only() {
        assert!(route("/video/VGVzdC5tcDQ"));
        for path in [
            "/api/sync/a",
            "/video/../api/sync/test",
            "/video/a?name=secret",
            "//host/",
        ] {
            assert!(!route(path));
        }
    }
}
