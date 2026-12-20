//! Exclusive USB upload transport. File bytes are checked in RAM before staging.
use crate::transport::Result;
use serialport::SerialPort;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    time::{Duration, Instant},
};

pub struct Usb {
    port: BufReader<Box<dyn SerialPort>>,
}

impl Usb {
    pub fn connect() -> Result<Self> {
        let rate = 921600;
        let device = serialport::available_ports()?
            .into_iter()
            .find(|port| {
                matches!(&port.port_type, serialport::SerialPortType::UsbPort(u)
                if u.vid == 0x1a86 && u.pid == 0x55d3 &&
                   u.serial_number.as_deref() == Some("5CF7152715"))
            })
            .ok_or("Chonkster USB adapter missing")?;
        let port = serialport::new(device.port_name, 921600)
            .timeout(Duration::from_secs(4))
            .dtr_on_open(false)
            .open()?;
        let mut usb = Self {
            port: BufReader::new(port),
        };
        writeln!(usb.port.get_mut(), "\nSM1 {rate}")?;
        if usb.line(5)? != format!("switch {rate}") {
            return Err("USB handshake failed".into());
        }
        std::thread::sleep(Duration::from_millis(80));
        writeln!(usb.port.get_mut(), "ping")?;
        if usb.line(5)? != "ready" {
            return Err("Check bulk rate.".into());
        }
        Ok(usb)
    }
    fn line(&mut self, secs: u64) -> Result<String> {
        let until = Instant::now() + Duration::from_secs(secs);
        loop {
            let mut b = vec![];
            match (&mut self.port).take(2048).read_until(b'\n', &mut b) {
                Ok(n) if n > 0 => {
                    if let Some(t) = b.strip_prefix(b"SM1 ") {
                        return Ok(std::str::from_utf8(t)?.trim().to_owned());
                    }
                }
                Err(e) if e.kind() != std::io::ErrorKind::TimedOut => return Err(e.into()),
                _ => {}
            }
            if Instant::now() >= until {
                return Err("Timed out waiting for Chonkster".into());
            }
        }
    }
    pub fn send(&mut self, packet: &[u8], verify: bool) -> Result<String> {
        let hash = Sha256::digest(packet);
        for retry in 0..8 {
            writeln!(self.port.get_mut(), "{} {hash:x}", packet.len())?;
            if self.line(6)? != "send" {
                return Err("USB framing error".into());
            }
            for chunk in packet.chunks(65536) {
                self.port.get_mut().write_all(chunk)?;
            }
            let response = self.line(if verify { 3600 } else { 45 })?;
            if response == "retry" {
                eprintln!("USB packet checksum failed, retrying");
                std::thread::sleep(Duration::from_millis(150 * (retry + 1)));
                continue;
            }
            if let Some((code, body)) = response.split_once(' ') {
                if matches!(code, "200" | "201") {
                    return Ok(body.to_string());
                }
                return Err(format!("Board refused upload ({code}) {body}").into());
            }
            return Err("Incomplete USB response".into());
        }
        Err("USB checksum failed. Check the cable and retry.".into())
    }
}
impl Drop for Usb {
    fn drop(&mut self) {
        let _ = writeln!(self.port.get_mut(), "bye");
        let _ = self.port.get_mut().flush();
    }
}
