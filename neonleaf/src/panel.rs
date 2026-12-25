use esp_idf_svc::{
    hal::{gpio::*, i2c::*, spi::*, units::Hertz},
    sys,
};
use std::{io, time::Duration};
pub fn mount() -> io::Result<()> {
    let config = sys::esp_vfs_fat_mount_config_t {
        format_if_mount_failed: false,
        max_files: 6,
        allocation_unit_size: 4096,
        ..Default::default()
    };
    let mut handle = sys::WL_INVALID_HANDLE as sys::wl_handle_t;
    let rc = unsafe {
        sys::esp_vfs_fat_spiflash_mount_rw_wl(
            c"/data".as_ptr(),
            c"storage".as_ptr(),
            &config,
            &mut handle,
        )
    };
    if rc != 0 {
        return Err(io::Error::other(format!(
            "Mount failed {rc}. Storage retained."
        )));
    }
    Ok(())
}

fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms))
}
pub fn run(
    state: neonleaf::web::Shared,
    p: Pins,
    spi: SPI2<'static>,
    bus: I2C0<'static>,
) -> Result<(), sys::EspError> {
    let mut bl = PinDriver::output(p.gpio1)?;
    bl.set_low()?;
    let mut dc = PinDriver::output(p.gpio42)?;
    // Leave the shared boot strap alone. Reset ST7789 through its command interface.
    let driver = SpiDriver::new(
        spi,
        p.gpio39,
        p.gpio38,
        Some(p.gpio40),
        &SpiDriverConfig::new().dma(Dma::Auto(4092)),
    )?;
    let mut lcd = SpiDeviceDriver::new(
        &driver,
        Some(p.gpio45),
        &SpiConfig::new().baudrate(Hertz(40_000_000)),
    )?;
    extern "C" {
        fn leaf_mount() -> u64;
    }
    let capacity = unsafe { leaf_mount() };
    if capacity > 0 && std::fs::create_dir_all("/sd/NEONLEAF").is_ok() {
        state
            .lock()
            .unwrap()
            .storage("/sd/NEONLEAF".into(), capacity);
    } else {
        let mut cs = PinDriver::output(p.gpio41)?;
        cs.set_high()?;
        std::mem::forget(cs);
    }
    let mut cmd = |b: u8, data: &[u8]| -> Result<(), sys::EspError> {
        dc.set_low()?;
        lcd.write(&[b])?;
        dc.set_high()?;
        if !data.is_empty() {
            lcd.write(data)?
        }
        Ok(())
    };
    cmd(0x01, &[])?;
    wait(150);
    cmd(0x11, &[])?;
    wait(130);
    cmd(0x36, &[0])?;
    cmd(0x3a, &[0x55])?;
    cmd(0x21, &[])?;
    cmd(0x13, &[])?;
    cmd(0x2a, &[0, 0, 0, 239])?;
    cmd(0x2b, &[0, 0, 1, 63])?;
    cmd(0x29, &[])?;
    wait(20);
    let mut touch = I2cDriver::new(
        bus,
        p.gpio48,
        p.gpio47,
        &I2cConfig::new().baudrate(Hertz(100_000)),
    )?;
    let imu = [0x6au8, 0x6b].into_iter().find(|&addr| {
        let mut id = [0];
        touch.write_read(addr, &[0], &mut id, 20).is_ok()
            && id[0] == 5
            && [[8, 0], [2, 0x60], [3, 0x16], [8, 1]]
                .iter()
                .all(|cfg| touch.write(addr, cfg, 20).is_ok())
    });
    let mut last_motion = std::time::Instant::now();
    fn read(touch: &mut I2cDriver<'_>, reg: u8, buf: &mut [u8]) -> Result<(), sys::EspError> {
        touch.write(0x15, &[reg], 20)?;
        touch.read(0x15, buf, 20)
    }
    let mut id = [0];
    let mut chip = None;
    // The touch controller can still be starting or asleep on a warm reset.
    for _ in 0..6 {
        if read(&mut touch, 0xa7, &mut id).is_ok() && id[0] == 0xb6 {
            chip = Some(id[0]);
            break;
        }
        wait(25)
    }
    println!("Neonleaf CST816D id {chip:?}");
    state.lock().unwrap().panel(chip);
    let mut usb = sys::usb_serial_jtag_driver_config_t {
        rx_buffer_size: 12288,
        tx_buffer_size: 4096,
    };
    extern "C" {
        fn usb_serial_jtag_vfs_use_driver();
    }
    // Drain the FIFO by interrupt even while SPI is drawing or writing the card.
    let buffered = unsafe { sys::usb_serial_jtag_driver_install(&mut usb) == 0 };
    if buffered {
        unsafe { usb_serial_jtag_vfs_use_driver() }
    }
    let mut console = std::io::stdin();
    let mut input = Vec::new();
    let mut buf = [0u8; 256];
    let mut last = std::time::Instant::now();
    let mut shown = 0;
    let mut released = 4;
    let mut stroke = None;
    loop {
        // ESP-IDF's USB Serial/JTAG VFS drains the available FIFO without blocking.
        use std::io::Read;
        for _ in 0..32 {
            let n = if buffered {
                unsafe {
                    sys::usb_serial_jtag_read_bytes(buf.as_mut_ptr().cast(), buf.len() as u32, 0)
                }
                .max(0) as usize
            } else {
                console.read(&mut buf).unwrap_or_default()
            };
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if b == b'\n' {
                    if let Some(reply) = state.lock().unwrap().usb(&input) {
                        if buffered {
                            let line = format!("NL1 {reply}\n");
                            for part in line.as_bytes().chunks(960) {
                                if unsafe {
                                    sys::usb_serial_jtag_write_bytes(
                                        part.as_ptr().cast(),
                                        part.len(),
                                        250,
                                    )
                                } != part.len() as i32
                                {
                                    break;
                                }
                            }
                        } else {
                            println!("NL1 {reply}")
                        }
                    }
                    input.clear();
                } else if input.len() < 8193 {
                    input.push(b)
                }
            }
        }
        if last.elapsed().as_secs() >= 3 {
            last = std::time::Instant::now();
            state.lock().unwrap().network(address());
        }
        let mut raw = [0; 5];
        let ready = read(&mut touch, 2, &mut raw).is_ok();
        if ready && chip.is_none() && read(&mut touch, 0xa7, &mut id).is_ok() && id[0] == 0xb6 {
            chip = Some(id[0]);
            state.lock().unwrap().panel(chip);
        }
        let down = ready && raw[0] & 15 == 1;
        if down {
            let x = u16::from_be_bytes([raw[1] & 15, raw[2]]);
            let y = u16::from_be_bytes([raw[3] & 15, raw[4]]);
            if x < 240 && y < 320 {
                let at = (x as usize, y as usize);
                let entry = stroke.get_or_insert((at, at, std::time::Instant::now()));
                entry.1 = at;
            }
        }
        released = if down { 0 } else { (released + 1).min(4) };
        if released == 3 {
            if let Some((from, to, start)) = stroke.take() {
                state
                    .lock()
                    .unwrap()
                    .gesture(from, to, start.elapsed().as_millis())
            }
        }
        if let Some(addr) = imu {
            let period = if state.lock().unwrap().clock_visible() {
                80
            } else {
                450
            };
            if last_motion.elapsed().as_millis() >= period {
                last_motion = std::time::Instant::now();
                let mut data = [0; 6];
                if touch.write_read(addr, &[0x35], &mut data, 20).is_ok() {
                    state.lock().unwrap().motion(std::array::from_fn(|i| {
                        i16::from_le_bytes([data[2 * i], data[2 * i + 1]])
                    }));
                }
            }
        }
        let image = {
            let mut r = state.lock().unwrap();
            r.tick();
            if shown != r.revision() {
                shown = r.revision();
                Some(r.frame())
            } else {
                None
            }
        };
        if let Some(pixels) = image {
            dc.set_low()?;
            lcd.write(&[0x2c])?;
            dc.set_high()?;
            for part in pixels.chunks(3840) {
                lcd.write(part)?
            }
            bl.set_high()?;
            state.lock().unwrap().painted();
        }
        wait(12)
    }
}

fn address() -> Option<String> {
    let mut info = sys::esp_netif_ip_info_t::default();
    unsafe {
        let interface = sys::esp_netif_get_handle_from_ifkey(c"WIFI_STA_DEF".as_ptr());
        if interface.is_null()
            || !sys::esp_netif_is_netif_up(interface)
            || sys::esp_netif_get_ip_info(interface, &mut info) != 0
            || info.ip.addr == 0
        {
            return None;
        }
    }
    Some(std::net::Ipv4Addr::from(info.ip.addr.to_ne_bytes()).to_string())
}
