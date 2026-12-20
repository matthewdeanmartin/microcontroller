use super::*;
use std::{fs::File, path::PathBuf, process::Child};

pub(crate) fn home() -> PathBuf {
    std::env::var_os("SHOJI_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("thumbOS")
        })
}
pub(crate) fn save(name: &str, data: &impl Serialize) -> std::io::Result<()> {
    let dir = home();
    std::fs::create_dir_all(&dir)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(&mut file, data)?;
    file.as_file().sync_all()?;
    file.persist(dir.join(name))?;
    Ok(())
}
fn key() -> Option<String> {
    std::env::var("SHOJI_WINDOW")
        .ok()
        .filter(|v| v.len() == 16 && v.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub(crate) fn lock(id: &str) -> std::io::Result<File> {
    std::fs::create_dir_all(home())?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home().join(format!("{id}.lock")))?;
    file.try_lock()?;
    Ok(file)
}
pub(super) fn running(id: &str) -> bool {
    lock(id).is_err_and(|err| err.kind() == std::io::ErrorKind::WouldBlock)
}
pub(crate) fn instance() -> Option<Option<File>> {
    match key() {
        Some(id) => {
            for _ in 0..3 {
                match lock(&id) {
                    Ok(file) => return Some(Some(file)),
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(30))
                    }
                    Err(_) => return Some(None),
                }
            }
            None
        }
        None => Some(None),
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
struct Placement {
    pos: [f32; 2],
    size: [f32; 2],
}
pub(crate) fn options(size: [f32; 2], min: [f32; 2]) -> eframe::NativeOptions {
    let mut vp = ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size(min);
    if let Some(id) = key()
        && let Ok(b) = std::fs::read(home().join(format!("{id}.json")))
        && let Ok(p) = serde_json::from_slice::<Placement>(&b)
        && p.size.iter().all(|s| (200.0..=12000.0).contains(s))
    {
        vp = vp.with_position(p.pos).with_inner_size(p.size);
    }
    eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    }
}
pub(crate) fn remember_position(ctx: &Context) {
    let Some(id) = key() else { return };
    let position = ctx.input(|i| {
        let v = i.viewport();
        if v.minimized == Some(true) || v.maximized == Some(true) {
            return None;
        }
        Some(Placement {
            pos: v.outer_rect?.min.into(),
            size: v.inner_rect?.size().into(),
        })
    });
    if let Some(p) = position {
        let field = Id::new("last-geometry");
        let changed = ctx.data_mut(|data| {
            let last = data.get_temp::<(Placement, Instant, bool)>(field);
            if last.is_none_or(|(old, _, _)| old != p) {
                data.insert_temp(field, (p, Instant::now(), true));
                return false;
            }
            let (_, at, dirty) = last.unwrap();
            if dirty && at.elapsed() >= Duration::from_millis(400) {
                data.insert_temp(field, (p, at, false));
                return true;
            }
            false
        });
        if changed || ctx.input(|i| i.viewport().close_requested()) {
            let _ = save(&format!("{id}.json"), &p);
        } else if ctx.data(|d| {
            d.get_temp::<(Placement, Instant, bool)>(field)
                .is_some_and(|s| s.2)
        }) {
            ctx.request_repaint_after(Duration::from_millis(420));
        }
    }
}

// Git Bash can give a Windows GUI process console handles that Windows
// refuses to duplicate (ERROR_NOT_SUPPORTED). None of these children use
// the terminal, including the bridge, which communicates over loopback.
pub(crate) fn gui_command(exe: PathBuf) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::{os::windows::process::CommandExt, process::Stdio};
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000); // CREATE_NO_WINDOW for the bridge
    }
    cmd
}

pub(super) fn window_command(id: &str) -> std::io::Result<std::process::Command> {
    let mut cmd = gui_command(std::env::current_exe()?);
    cmd.env_remove("EFRAME_SCREENSHOT_TO")
        .env("SHOJI_WINDOW", id);
    Ok(cmd)
}

pub(crate) struct Bridge(Child);
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(crate) fn bridge() -> Option<Bridge> {
    if !std::env::args().any(|a| a == "--chonkster") {
        return None;
    }
    let port = std::env::var("SHOJI_PORT").ok()?.parse::<u16>().ok()?;
    start_bridge(port)
}
pub(crate) fn start_bridge(port: u16) -> Option<Bridge> {
    if std::net::TcpStream::connect_timeout(
        &([127, 0, 0, 1], port).into(),
        Duration::from_millis(60),
    )
    .is_ok()
    {
        return None;
    }
    let mut cmd = gui_command(
        std::env::current_exe()
            .ok()?
            .with_file_name("shoji-bridge.exe"),
    );
    cmd.env("SHOJI_PORT", port.to_string());
    cmd.arg(discovery::usb_port().unwrap_or_else(|| "--wifi".into()));
    cmd.spawn().ok().map(Bridge)
}
pub(super) fn start(p: &Profile) -> std::io::Result<Child> {
    let mut cmd = window_command(&p.key())?;
    let (arg, url, ip) = match p.kind {
        Kind::Files => {
            let port = std::env::var("BOARD_PORT").unwrap_or_else(|_| "3111".into());
            return cmd.arg("--chonkster").env("SHOJI_PORT", port).spawn();
        }
        Kind::Docs => ("--storage", "SHOJI_STORAGE", "SHOJI_RS_IP"),
        Kind::Metrics => ("--metrics", "SHOJI_METRICS", "SHOJI_HM_IP"),
        Kind::Town => ("--town", "SHOJI_SERVICE", "SHOJI_SERVICE_IP"),
        Kind::Bots => ("--bots", "SHOJI_SERVICE", "SHOJI_SERVICE_IP"),
        Kind::Published => ("--served", "SHOJI_SERVICE", "SHOJI_SERVICE_IP"),
        Kind::Party => ("--party", "SHOJI_SERVICE", "SHOJI_SERVICE_IP"),
        Kind::Mail => ("--mail", "SHOJI_SERVICE", "SHOJI_SERVICE_IP"),
        Kind::Sre => ("--sre", "SHOJI_SRE", "SHOJI_SRE_IP"),
    };
    cmd.arg(arg).env(url, &p.origin).env_remove(ip);
    if let Some(addr) = p.ip {
        cmd.env(ip, addr.to_string());
    }
    cmd.spawn()
}
