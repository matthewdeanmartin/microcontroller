//! Relay Shoji frames over USB or one authenticated LAN connection.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use thumbos::{
    protocol::{Event, Reply},
    transport::{Backend, Result, serve_backend},
};

trait Channel: Read + Write + Send {}
impl<T: Read + Write + Send> Channel for T {}
struct Wire {
    port: BufReader<Box<dyn Channel>>,
    seq: u32,
}
impl Wire {
    fn call(&mut self, id: u32, event: &Event) -> Result<Reply> {
        self.seq = self.seq.wrapping_add(1);
        let json = serde_json::to_string(&(self.seq, id, event))?;
        if json.len() > 96 * 1024 {
            return Err("Frame too long".into());
        }
        let frame = format!("\nSH1 {json}\n");
        self.port.get_mut().write_all(frame.as_bytes())?;
        let prefix = format!("SH1 {} ", self.seq);
        for _ in 0..16 {
            let mut buf = Vec::new();
            let n = (&mut self.port)
                .take(192 * 1024)
                .read_until(b'\n', &mut buf)?;
            if n == 0 || !buf.ends_with(b"\n") {
                return Err("Incomplete display reply".into());
            }
            if let Some(data) = buf.strip_prefix(prefix.as_bytes()) {
                return Ok(serde_json::from_slice(data)?);
            }
        }
        Err("No matching display response".into())
    }
}
// A removed CH343 handle never becomes usable again. Reopen only on a new
// display handshake. Old sessions must never send commands on the new wire.
struct Cable {
    device: String,
    wire: Option<Wire>,
    generation: u64,
}
impl Cable {
    fn call(&mut self, generation: &mut u64, id: u32, event: &Event) -> Result<Reply> {
        if event.op == "hello" {
            if self.wire.is_none() {
                self.wire = Some(connect(&self.device)?);
                self.generation += 1;
            }
            *generation = self.generation;
        }
        if *generation != self.generation {
            return Err("Display connection changed".into());
        }
        let result = self
            .wire
            .as_mut()
            .ok_or("Chonkster disconnected")?
            .call(id, event);
        if result.is_err()
            || matches!(&result,Ok(Reply::Error{message}) if message=="Reconnect to Chonkster.")
        {
            self.wire = None;
            return Err("Lost Chonkster connection".into());
        }
        result
    }
}
struct Display {
    wire: Arc<Mutex<Cable>>,
    generation: u64,
    id: u32,
    busy: bool,
    opened: bool,
}
impl Backend for Display {
    fn busy(&self) -> bool {
        self.busy
    }
    fn dispatch(&mut self, event: Event) -> Result<Reply> {
        if !self.opened && event.op != "hello" {
            return Err("Expected hello".into());
        }
        let result = self
            .wire
            .lock()
            .unwrap()
            .call(&mut self.generation, self.id, &event)?;
        self.opened = true;
        self.busy = matches!(&result,Reply::Ack{..} if event.op!="finish")
            || matches!(&result, Reply::Chunk { done: false, .. });
        Ok(result)
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        if self.opened
            && let Ok(mut wire) = self.wire.lock()
        {
            let _ = wire.call(&mut self.generation, self.id, &Event::new("close_link"));
        }
    }
}

fn connect(device: &str) -> Result<Wire> {
    let serial: Box<dyn Channel> = if device == "--wifi" {
        #[cfg(feature = "desktop")]
        {
            Box::new(thumbos::player::display_stream()?)
        }
        #[cfg(not(feature = "desktop"))]
        {
            return Err("Wi-Fi requires a desktop build.".into());
        }
    } else {
        Box::new(
            serialport::new(device, 921600)
                .timeout(Duration::from_secs(3))
                .dtr_on_open(false)
                .open()?,
        )
    };
    let mut wire = Wire {
        port: BufReader::new(serial),
        seq: 0,
    };
    let mut ready = false;
    for _ in 0..3 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        if let Ok(Reply::Ack { offset: 0 }) = wire.call(
            0,
            &Event {
                size: now,
                ..Event::new("reset_link")
            },
        ) {
            ready = true;
            break;
        }
    }
    if !ready {
        return Err(format!("No thumbOS firmware response on {device}").into());
    }
    Ok(wire)
}

fn main() -> Result<()> {
    let device = std::env::args().nth(1).unwrap_or_else(|| "COM4".into());
    let port = std::env::var("SHOJI_PORT").map_or(Ok(3111), |p| p.parse::<u16>())?;
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let mut wire = connect(&device)?;
    let Reply::View(v) = wire.call(1, &Event::new("hello"))? else {
        return Err("No P4 file view".into());
    };
    println!(
        "{} • {} bytes free • {} • http://127.0.0.1:{port}/",
        v.title, v.disk.free, device
    );
    wire.call(1, &Event::new("close_link"))?;
    let wire = Arc::new(Mutex::new(Cable {
        device,
        wire: Some(wire),
        generation: 1,
    }));
    let next = Arc::new(AtomicU32::new(2));
    serve_backend(listener, true, move || Display {
        generation: 0,
        wire: wire.clone(),
        id: next.fetch_add(1, Ordering::Relaxed),
        busy: false,
        opened: false,
    })?;
    Ok(())
}
