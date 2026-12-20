//! Local control of Chonkster's radio. Never change the PC's Wi-Fi network.
use std::{
    io::{BufRead, BufReader, Read, Write},
    time::{Duration, Instant},
};
use thumbos::{
    protocol::{Event, Reply},
    transport::Result,
};
fn main() -> Result<()> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "usb-info".into());
    let port = serialport::available_ports()?
        .into_iter()
        .find(|p| {
            matches!(&p.port_type, serialport::SerialPortType::UsbPort(i)
            if i.vid == 0x1a86 && i.pid == 0x55d3
                && i.serial_number.as_deref() == Some("5CF7152715"))
        })
        .ok_or("No Chonkster CH343 detected")?;
    println!(
        "Chonkster   {}   CH343 serial adapter   921600 baud",
        port.port_name
    );
    if mode == "usb-info" {
        println!(
            "The connected interface is USB-to-UART. Native USB requires a separate confirmed P4 data connector."
        );
        return Ok(());
    }
    if !matches!(mode.as_str(), "direct-on" | "direct-off" | "direct-status") {
        return Err("Expected direct-on, direct-off, direct-status or usb-info".into());
    }
    let mut wire = BufReader::new(
        serialport::new(port.port_name, 921600)
            .dtr_on_open(false)
            .timeout(Duration::from_secs(3))
            .open()?,
    );
    let mut seq = 0;
    let mut send = |op: &str| -> Result<Reply> {
        seq += 1;
        let frame = serde_json::to_string(&(seq, 0x52414449u32, Event::new(op)))?;
        writeln!(wire.get_mut(), "\nSH1 {frame}")?;
        let prefix = format!("SH1 {seq} ");
        for _ in 0..16 {
            let mut buf = vec![];
            (&mut wire).take(128 * 1024).read_until(b'\n', &mut buf)?;
            if let Some(raw) = buf.strip_prefix(prefix.as_bytes()) {
                let reply: Reply = serde_json::from_slice(raw)?;
                if let Reply::Error { message } = reply {
                    return Err(message.into());
                }
                return Ok(reply);
            }
        }
        Err("No Shoji reply".into())
    };
    if !matches!(send("hello")?,Reply::View(v) if v.disk.on_device) {
        return Err("Wrong device".into());
    }
    let change = (|| -> Result<()> {
        if mode != "direct-status" {
            if !matches!(
                send(if mode == "direct-on" {
                    "direct_on"
                } else {
                    "direct_off"
                })?,
                Reply::Ack { .. }
            ) {
                return Err("Radio mode change failed".into());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let until = Instant::now() + Duration::from_secs(12);
        loop {
            let Reply::Preview { text, .. } = send("media_status")? else {
                return Err("Expected Wi-Fi status".into());
            };
            if text != "0.0.0.0"
                && (mode == "direct-status" || (text == "192.168.4.1") == (mode == "direct-on"))
            {
                println!("Board IP   {text}");
                if text == "192.168.4.1" {
                    println!(
                        "Join Chonkster-Direct. Password file: .local/media/direct.token\nUse MEDIA_IP=192.168.4.1 make wifi"
                    );
                }
                return Ok(());
            }
            if Instant::now() >= until {
                return Err("No IP yet. Check make direct-status.".into());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    })();
    let _ = send("close_link");
    change
}
