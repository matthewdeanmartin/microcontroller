//! Shoji client. COM4 is a CH343 connected to the P4 console UART.
#[path = "../../src/app.rs"]
#[allow(dead_code)]
mod app;
mod bulk;
#[path = "../../src/catalog.rs"]
mod catalog;
#[path = "../../src/cross.rs"]
mod cross;
mod flash;
#[path = "../../src/timer.rs"]
mod timer;
fn set_clock(seconds: u64) -> Result<(), &'static str> {
    let now = sys::timeval {
        tv_sec: seconds as _,
        tv_usec: 0,
    };
    if unsafe { sys::settimeofday(&now, std::ptr::null()) } != 0 {
        return Err("Unable to set P4 clock");
    }
    Ok(())
}
fn uptime_ms() -> u64 {
    (unsafe { sys::esp_timer_get_time() as u64 }) / 1000
}
fn timer_request(action: &str, value: u64) -> Result<serde_json::Value, &'static str> {
    static TIMER: std::sync::LazyLock<std::sync::Mutex<timer::Timer>> =
        std::sync::LazyLock::new(Default::default);
    let mut t = TIMER.lock().unwrap();
    let now = uptime_ms();
    if action == "sync" && (1700000000..=4102444800).contains(&value) {
        set_clock(value)?;
        t.apply(now, "status", 0)
    } else {
        t.apply(now, action, value)
    }
}
#[path = "../../src/maintenance.rs"]
mod maintenance;
#[path = "../../src/media.rs"]
mod media;
mod network;
#[path = "../../src/pair.rs"]
mod pair;
#[path = "../../shoji-model/src/lib.rs"]
#[allow(dead_code)]
mod protocol;
#[path = "../../src/rest.rs"]
#[allow(dead_code)]
mod rest;
#[path = "../../src/storage.rs"]
mod storage;
use app::Session;
use esp_idf_sys as sys;
use protocol::{Event, Reply};
use std::{collections::HashMap, path::Path};

fn resources() -> serde_json::Value {
    let heap = |caps| unsafe {
        serde_json::json!({
            "free":sys::heap_caps_get_free_size(caps),
            "minimum":sys::heap_caps_get_minimum_free_size(caps),
            "largest":sys::heap_caps_get_largest_free_block(caps)
        })
    };
    let bytes = sys::MALLOC_CAP_8BIT;
    static SENSOR: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _lock = SENSOR.lock().unwrap();
    let mut celsius = 0.0f32;
    let temperature = (unsafe { sys::thumb_die_celsius(&mut celsius) } == 0 && celsius.is_finite())
        .then_some(celsius);
    let (mut channel, mut losses) = (0, 0);
    let rssi = unsafe { sys::thumb_wifi_signal(&mut channel, &mut losses) };
    let reason = unsafe { std::ffi::CStr::from_ptr(sys::thumb_reset_reason()) }.to_string_lossy();
    let uptime = uptime_ms();
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .filter(|v| v.as_secs() >= 1_577_836_800)
        .map_or(0, |v| v.as_millis() as u64);
    serde_json::json!({
        "uptime_ms":uptime,"wall_ms":wall,
        "reset_reason":reason,"wifi":{"rssi":(rssi<0).then_some(rssi),"channel":channel,"disconnects":losses},
        "uptime_seconds": unsafe {sys::esp_timer_get_time()} / 1000000,
        "die_celsius":temperature,
        "internal":heap(sys::MALLOC_CAP_INTERNAL|bytes),
        "dma":heap(sys::MALLOC_CAP_INTERNAL|sys::MALLOC_CAP_DMA|bytes),
        "psram":heap(sys::MALLOC_CAP_SPIRAM|bytes)
    })
}

fn mount_sd() -> std::io::Result<storage::Shared> {
    unsafe {
        sys::esp!(sys::thumb_sd_mount()).map_err(std::io::Error::other)?;
    }
    let root = Path::new("/sd/thumbos");
    let result = (|| {
        if !root.try_exists()? {
            std::fs::create_dir(root)?;
        }
        let drive = storage::Drive::create(root)?;
        drive.lock().unwrap().prepare_library()?;
        Ok(drive)
    })();
    if result.is_err() {
        unsafe {
            sys::thumb_sd_eject();
        }
    }
    result
}

fn execute(
    sessions: &mut HashMap<u32, Session>,
    drive: &storage::Shared,
    sd: &mut Option<storage::Shared>,
    id: u32,
    e: Event,
) -> Reply {
    let ack = Reply::Ack { offset: 0 };
    if id == 0 && e.op == "reset_link" {
        // Seed the UTC clock for FAT when USB connects.
        if (1_577_836_800..4_102_444_800).contains(&e.size) {
            if let Err(message) = set_clock(e.size) {
                return Reply::Error {
                    message: message.into(),
                };
            }
        }
        sessions.clear();
        return ack;
    }
    if e.op == "close_link" {
        sessions.remove(&id);
        return ack;
    }
    if e.op == "hello" {
        if sessions.len() >= 4 && !sessions.contains_key(&id) {
            return Reply::Error {
                message: "All four Chonkster display slots are in use.".into(),
            };
        }
        sessions.insert(id, Session::new(drive.clone()));
    }
    let Some(session) = sessions.get_mut(&id) else {
        return Reply::Error {
            message: "Reconnect to Chonkster.".into(),
        };
    };
    if e.op == "timer" {
        return match timer_request(&e.name, e.size) {
            Ok(v) => Reply::Preview {
                name: "Timer".into(),
                text: v.to_string(),
                truncated: false,
            },
            Err(message) => Reply::Error {
                message: message.into(),
            },
        };
    }
    if e.op == "resources" {
        let info = resources();
        return Reply::Preview {
            name: "Memory in bytes".into(),
            text: info.to_string(),
            truncated: false,
        };
    }
    if e.op == "media_status" {
        return Reply::Preview {
            name: "Chonkster media".into(),
            text: network::address(),
            truncated: false,
        };
    }
    let on_sd = !std::sync::Arc::ptr_eq(session.volume(), drive);
    // REST selection never mounts an ejected card as a side effect of a read.
    let mut e = e;
    if e.op == "select_sd" {
        if session.busy() {
            return Reply::Error {
                message: "Transfer in progress.".into(),
            };
        }
        let Some(card) = sd.as_ref() else {
            return Reply::Error {
                message: "SD card offline.".into(),
            };
        };
        *session = Session::new(card.clone());
        e = Event::new("refresh");
    }
    if matches!(e.op.as_str(), "copy_sd" | "copy_flash") {
        let dest = if e.op == "copy_flash" {
            Some(drive)
        } else {
            sd.as_ref()
        };
        return match dest {
            Some(d) => session.copy_to(&e.name, d),
            None => Reply::Error {
                message: "Mount SD card first.".into(),
            },
        };
    }
    let mut event = e;
    let mut ejected = false;
    if matches!(event.op.as_str(), "volume_sd" | "volume_flash")
        || (on_sd && matches!(event.op.as_str(), "mount" | "eject"))
    {
        if let Err(err) = session.volume().lock().unwrap().idle() {
            return Reply::Error {
                message: err.to_string(),
            };
        }
        match event.op.as_str() {
            "volume_flash" => *session = Session::new(drive.clone()),
            "eject" => {
                if !sd
                    .as_ref()
                    .is_some_and(|current| std::sync::Arc::ptr_eq(current, session.volume()))
                {
                    return Reply::Error {
                        message: "This card is already offline.".into(),
                    };
                }
                let card = session.volume().clone();
                let mut guard = card.lock().unwrap();
                if let Err(err) = guard.idle() {
                    return Reply::Error {
                        message: err.to_string(),
                    };
                }
                let marker = Path::new("/ssd/AutoSD");
                if marker.exists() && std::fs::remove_file(marker).is_err() {
                    return Reply::Error {
                        message: "Could not disable automatic mounting.".into(),
                    };
                }
                if let Err(err) = unsafe { sys::esp!(sys::thumb_sd_eject()) } {
                    return Reply::Error {
                        message: format!("Could not eject SD card: {err}"),
                    };
                }
                // Other displays keep an offline handle until an explicit remount.
                guard.mounted = false;
                drop(guard);
                sd.take();
                *session = Session::new(session.volume().clone());
                ejected = true;
            }
            _ => {
                if sd.is_none() {
                    match mount_sd() {
                        Ok(card) => {
                            let _ = std::fs::write("/ssd/AutoSD", b"1");
                            *sd = Some(card);
                        }
                        Err(err) => {
                            return Reply::Error {
                                message: format!(
                                    "Cannot mount SD card ({err}). Check insertion and FAT format."
                                ),
                            };
                        }
                    }
                }
                *session = Session::new(sd.as_ref().unwrap().clone());
            }
        }
        event = Event::new("refresh");
    }
    let mut reply = session.handle(event);
    if let Reply::View(view) = &mut reply {
        view.title = format!(
            "File Manager  •  ESP32-P4  •  {} MiB PSRAM",
            unsafe { sys::esp_psram_get_size() } / 1048576
        );
        let card = view.disk.sd;
        view.actions.push(protocol::Action {
            group: "Drive".into(),
            input: String::new(),
            enabled: !view.disk.scanning,
            op: if card { "volume_flash" } else { "volume_sd" }.into(),
            label: if card {
                "Internal flash (S:)"
            } else if sd.is_some() {
                "SD card (D:)"
            } else {
                "Mount SD card (D:)"
            }
            .into(),
        });
        if !view.trash && view.disk.mounted {
            let (op, label) = if card {
                ("copy_flash", "Copy to S:")
            } else {
                ("copy_sd", "Copy to D:")
            };
            view.actions.push(protocol::Action {
                op: op.into(),
                label: label.into(),
                group: "Item".into(),
                input: "file".into(),
                enabled: sd.is_some(),
            });
        }
        if card {
            for a in &mut view.actions {
                a.label = a.label.replace("SSD", "SD card");
            }
            view.breadcrumbs[0] = if view.trash { "SD Trash" } else { "SD card" }.into();
            view.path = view.breadcrumbs.join(" / ");
            if ejected {
                view.status = "SD card ejected. Safe to remove.".into();
            }
        }
        if view.status == "Virtual SSD ejected" {
            view.status = "Flash volume offline".into();
        }
    }
    reply
}
fn main() {
    sys::link_patches();
    unsafe {
        sys::esp!(sys::uart_driver_install(
            0,
            32768,
            0,
            0,
            std::ptr::null_mut(),
            0
        ))
        .unwrap();
        sys::esp!(sys::uart_set_baudrate(0, 921600)).unwrap();
    }
    flash::mount();
    let drive = storage::Drive::create(Path::new("/ssd")).unwrap();
    let sd = std::sync::Arc::new(std::sync::Mutex::new(
        if Path::new("/ssd/AutoSD").is_file() {
            mount_sd().ok()
        } else {
            None
        },
    ));
    network::start(sd.clone(), drive.clone());
    let mut sessions = HashMap::new();
    let mut line = Vec::with_capacity(1024);
    let mut bytes = [0u8; 1024];
    loop {
        let count =
            unsafe { sys::uart_read_bytes(0, bytes.as_mut_ptr().cast(), bytes.len() as _, 10) };
        for &b in &bytes[..count.max(0) as usize] {
            if b != b'\n' {
                if line.len() < 100 * 1024 {
                    line.push(b);
                }
                continue;
            }
            let msg = std::mem::take(&mut line);
            if let Some(speed) = msg
                .strip_prefix(b"SM1 ")
                .and_then(|s| std::str::from_utf8(s).ok())
                .and_then(|s| s.parse::<u32>().ok())
            {
                bulk::run(speed, &sd);
                continue;
            }
            let Some(payload) = msg.strip_prefix(b"SH1 ") else {
                continue;
            };
            let Ok((seq, id, e)) = serde_json::from_slice::<(u32, u32, Event)>(payload) else {
                continue;
            };
            let result = if matches!(e.op.as_str(), "direct_on" | "direct_off") {
                let password = if e.op == "direct_on" {
                    include_str!("../../.local/media/direct.token").trim()
                } else {
                    ""
                };
                let key = std::ffi::CString::new(password).unwrap();
                let rc = unsafe { sys::thumb_direct(key.as_ptr()) };
                if rc == 0 {
                    Reply::Ack { offset: 0 }
                } else {
                    Reply::Error {
                        message: format!("Wi-Fi mode change failed ({rc})"),
                    }
                }
            } else {
                execute(&mut sessions, &drive, &mut sd.lock().unwrap(), id, e)
            };
            let out = format!("SH1 {seq} {}\n", serde_json::to_string(&result).unwrap());
            unsafe {
                sys::uart_write_bytes(0, out.as_ptr().cast(), out.len() as _);
            }
        }
    }
}
