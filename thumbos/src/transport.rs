use crate::{app::Session, protocol::*, storage::Shared};
use std::{
    io::{self, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};
use tungstenite::{
    Message, WebSocket,
    handshake::server::{Request, Response},
    protocol::WebSocketConfig,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub fn serve(listener: TcpListener, drive: Shared) -> io::Result<()> {
    serve_backend(listener, false, move || Session::new(drive.clone()))
}

pub use crate::rest::Backend;

pub fn serve_backend<B: Backend>(
    listener: TcpListener,
    board: bool,
    factory: impl Fn() -> B + Clone + Send + 'static,
) -> io::Result<()> {
    for incoming in listener.incoming() {
        let stream = incoming?;
        if !stream.peer_addr()?.ip().is_loopback() {
            continue;
        }
        let create = factory.clone();
        thread::spawn(move || {
            let _ = connection(stream, board, create);
        });
    }
    Ok(())
}

#[allow(clippy::result_large_err)]
fn connection<B: Backend>(
    mut stream: TcpStream,
    board: bool,
    create: impl FnOnce() -> B,
) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    stream.set_nodelay(true)?;
    let host = stream.local_addr()?.to_string();
    let mut buf = [0; 16];
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stream.peek(&mut buf)? < 8 {
        if std::time::Instant::now() > deadline {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    if buf.starts_with(b"GET / ") {
        use std::io::{BufRead, BufReader, Read};
        let mut reader = BufReader::new((&stream).take(16384));
        let mut line = String::new();
        let mut valid = false;
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line == "\r\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':')
                && k.eq_ignore_ascii_case("host")
            {
                valid = v.trim() == host;
            }
        }
        if !valid {
            return Ok(());
        }
        let html = include_str!("browser.html");
        let page;
        let html = if board {
            page = html
                .replace(
                    "<html lang=\"en\">",
                    "<html lang=\"en\" data-device=\"p4\">",
                )
                .replace("Simulated SSD", "P4 internal flash")
                .replace("Windows host space", "Volume space");
            &page
        } else {
            html
        };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src ws://{host}; frame-ancestors 'none'; base-uri 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{html}",
            html.len()
        )?;
        return Ok(());
    }
    if !buf.starts_with(b"GET /sho") {
        return crate::rest::serve(stream, board, create);
    }
    let mut socket = tungstenite::accept_hdr_with_config(
        stream,
        move |req: &Request, res: Response| {
            if req.uri().path() != "/shoji/v1"
                || req.headers().get("host").is_none_or(|h| h != host.as_str())
                || req
                    .headers()
                    .get("origin")
                    .is_some_and(|v| v != format!("http://{host}").as_str())
            {
                return Err(tungstenite::http::Response::builder()
                    .status(403)
                    .body(None)
                    .unwrap());
            }
            Ok(res)
        },
        Some(
            WebSocketConfig::default()
                .max_message_size(Some(96 * 1024))
                .max_frame_size(Some(96 * 1024)),
        ),
    )?;
    let mut session = create();
    loop {
        socket
            .get_mut()
            .set_read_timeout(Some(Duration::from_secs(if session.busy() {
                30
            } else {
                600
            })))?;
        match socket.read()? {
            Message::Text(s) => {
                let e: Event = serde_json::from_str(&s)?;
                let r = session.dispatch(e)?;
                socket.send(Message::Text(serde_json::to_string(&r)?.into()))?;
            }
            Message::Close(_) => break,
            _ => socket.flush()?,
        }
    }
    Ok(())
}

pub struct Link(WebSocket<TcpStream>);
impl Link {
    pub fn connect(port: u16) -> Result<Self> {
        let stream =
            TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let (ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/shoji/v1"), stream)?;
        Ok(Self(ws))
    }
    pub fn request(&mut self, e: &Event) -> Result<Reply> {
        self.0
            .send(Message::Text(serde_json::to_string(e)?.into()))?;
        loop {
            match self.0.read()? {
                Message::Text(msg) => return Ok(serde_json::from_str(&msg)?),
                Message::Close(_) => return Err("Disconnected".into()),
                _ => self.0.flush()?,
            }
        }
    }
}
