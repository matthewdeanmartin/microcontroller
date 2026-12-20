//! Optional stop-and-wait bulk transport for the existing media sync API.
//! UART is restored on exit or idle. Never interpret unverified file bytes as commands.
use esp_idf_sys as sys;
use std::io::{self, BufReader, Cursor, Read, Write};
struct Packet {
    input: Cursor<Vec<u8>>,
    out: Vec<u8>,
}
impl Read for Packet {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.input.read(b)
    }
}
impl Write for Packet {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.out.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn send(s: &str) {
    unsafe {
        sys::uart_write_bytes(0, s.as_ptr().cast(), s.len() as _);
        sys::uart_wait_tx_done(0, 1000);
    }
}
fn read(buf: &mut [u8], ticks: u32) -> usize {
    unsafe {
        sys::uart_read_bytes(0, buf.as_mut_ptr().cast(), buf.len() as _, ticks).max(0) as usize
    }
}
fn request(data: Vec<u8>, sd: &crate::media::Rack) -> io::Result<String> {
    let mut wire = Packet {
        input: Cursor::new(data),
        out: Vec::new(),
    };
    let mut stream = BufReader::new(&mut wire);
    let raw = crate::media::read_header(&mut stream)?;
    if !raw.starts_with("PUT /api/sync/") && !raw.starts_with("GET /api/sync/") {
        return Err(io::Error::other("route"));
    }
    crate::media::serve_request(
        stream,
        &raw,
        sd,
        "",
        include_str!("../../.local/media/write.token").trim(),
        [
            "",
            include_str!("../../.local/media/matt-write.token").trim(),
        ],
    )?;
    let response = String::from_utf8(wire.out).map_err(io::Error::other)?;
    let code = response.split_ascii_whitespace().nth(1).unwrap_or("500");
    let body = response.split_once("\r\n\r\n").map(|p| p.1).unwrap_or("");
    Ok(format!("{code} {body}"))
}
pub fn run(speed: u32, sd: &crate::media::Rack) {
    if speed != 921600 {
        return;
    }
    send("\nSM1 switch 921600\n");
    let mut line = Vec::new();
    loop {
        let mut byte = [0];
        if read(&mut byte, 6000) != 1 || line.len() > 150 {
            break;
        }
        if byte[0] != b'\n' {
            line.push(byte[0]);
            continue;
        }
        let raw = std::mem::take(&mut line);
        if raw == b"bye" {
            break;
        }
        if raw == b"ping" {
            send("SM1 ready\n");
            continue;
        }
        let Ok(text) = std::str::from_utf8(&raw) else {
            break;
        };
        let Some((n, digest)) = text.split_once(' ') else {
            break;
        };
        let Ok(n) = n.parse::<usize>() else { break };
        if n == 0 || n > 4 * 1024 * 1024 + 8192 || digest.len() != 64 {
            break;
        }
        let mut packet = Vec::new();
        if packet.try_reserve_exact(n).is_err() {
            break;
        }
        packet.resize(n, 0u8);
        send("SM1 send\n");
        let mut pos = 0;
        while pos < n {
            let end = (pos + 4096).min(n);
            let got = read(&mut packet[pos..end], 1600);
            if got == 0 {
                break;
            }
            pos += got;
        }
        let mut hash = [0u8; 32];
        if pos != n
            || unsafe { sys::mbedtls_sha256(packet.as_ptr(), n as _, hash.as_mut_ptr(), 0) } != 0
            || hash.iter().map(|b| format!("{b:02x}")).collect::<String>() != digest
        {
            send("SM1 retry\n");
            continue;
        }
        match request(packet, sd) {
            Ok(text) => send(&format!("SM1 {text}\n")),
            Err(_) => send("SM1 500 SD operation failed\n"),
        }
    }
    unsafe {
        sys::uart_flush_input(0);
    }
}
