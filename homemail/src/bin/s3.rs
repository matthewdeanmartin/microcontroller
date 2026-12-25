use esp_idf_svc::{hal::peripherals::Peripherals, sys};
use homemail::{accounts::Accounts, store::Store};
use miniframework::esp::{self, BoardConfig};
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    os::fd::AsRawFd,
    path::Path,
    thread,
    time::Duration,
};

const CERT: &[u8] = concat!(include_str!("../../certs/homemail.crt"), "\0").as_bytes();
const KEY: &[u8] = concat!(include_str!("../../certs/homemail.key"), "\0").as_bytes();
struct Stream {
    ctx: std::ptr::NonNull<sys::esp_tls_t>,
    _socket: TcpStream,
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe { sys::esp_tls_server_session_delete(self.ctx.as_ptr()) }
    }
}
fn count(n: isize) -> io::Result<usize> {
    if matches!(n, -0x6900 | -0x6800) {
        return Err(io::ErrorKind::TimedOut.into());
    }
    usize::try_from(n).map_err(|_| io::Error::other(format!("TLS I/O {n}")))
}
impl Read for Stream {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        count(unsafe { sys::esp_tls_conn_read(self.ctx.as_ptr(), b.as_mut_ptr().cast(), b.len()) })
    }
}
impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        count(unsafe { sys::esp_tls_conn_write(self.ctx.as_ptr(), b.as_ptr().cast(), b.len()) })
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn mail_socket(socket: TcpStream) -> io::Result<Stream> {
    socket.set_read_timeout(Some(Duration::from_secs(45)))?;
    socket.set_write_timeout(Some(Duration::from_secs(30)))?;
    // Static PEM buffers and the accepted descriptor outlive the IDF session.
    let ctx =
        std::ptr::NonNull::new(unsafe { sys::esp_tls_init() }).ok_or(io::ErrorKind::OutOfMemory)?;
    let mut config = sys::esp_tls_cfg_server_t::default();
    config.__bindgen_anon_3.servercert_buf = CERT.as_ptr();
    config.__bindgen_anon_4.servercert_bytes = CERT.len() as _;
    config.__bindgen_anon_5.serverkey_buf = KEY.as_ptr();
    config.__bindgen_anon_6.serverkey_bytes = KEY.len() as _;
    let stream = Stream {
        ctx,
        _socket: socket,
    };
    if unsafe {
        sys::esp_tls_server_session_create(&mut config, stream._socket.as_raw_fd(), ctx.as_ptr())
    } != 0
    {
        return Err(io::Error::other("TLS handshake failed"));
    }
    Ok(stream)
}
// A vanished client must eventually release the board's single POP worker.
fn pop_keepalive(socket: &TcpStream) -> io::Result<()> {
    for (level, option, value) in [
        (sys::SOL_SOCKET, sys::SO_KEEPALIVE, 1_i32),
        (sys::IPPROTO_TCP, sys::TCP_KEEPIDLE, 60),
        (sys::IPPROTO_TCP, sys::TCP_KEEPINTVL, 15),
        (sys::IPPROTO_TCP, sys::TCP_KEEPCNT, 4),
    ] {
        // lwIP copies the integer option before returning.
        let status = unsafe {
            sys::lwip_setsockopt(
                socket.as_raw_fd(),
                level as _,
                option as _,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of_val(&value) as _,
            )
        };
        if status != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
fn open_volume() -> io::Result<(Accounts, Store)> {
    let config = sys::esp_vfs_fat_mount_config_t {
        format_if_mount_failed: false,
        max_files: 5,
        ..Default::default()
    };
    let mut handle = sys::WL_INVALID_HANDLE as sys::wl_handle_t;
    sys::esp!(unsafe {
        sys::esp_vfs_fat_spiflash_mount_rw_wl(
            c"/data".as_ptr(),
            c"storage".as_ptr(),
            &config,
            &mut handle,
        )
    })
    .map_err(io::Error::other)?;
    Ok((
        Accounts::open(Path::new("/data/accounts"))?,
        Store::open(Path::new("/data/mail.log"))?,
    ))
}
fn main() {
    if let Err(e) = run() {
        esp::fail(&e.to_string())
    }
}
fn run() -> Result<(), esp::Error> {
    esp::init();
    esp::board_marker("HOMEMAIL-BOARD:s3:homemail.local;");
    let p = Peripherals::take()?;
    let cfg = BoardConfig {
        led: match option_env!("HOMEMAIL_STATUS_LED") {
            Some("off") => None,
            _ => Some(esp::Led::morse(
                p.pins.gpio48,
                miniframework::status::Wiring::Ws2812 { rgb: [0, 20, 12] },
                "Home Mail",
            )?),
        },
        app_core: None,
        wait_for_wifi: false,
        psram_stacks: true,
        cert_pem: CERT,
        key_pem: KEY,
        ..BoardConfig::s3(
            env!("HOMEMAIL_SSID"),
            env!("HOMEMAIL_WIFI_PASSWORD"),
            "homemail",
        )
    };
    let board = esp::start(cfg, p.modem)?;
    let smtp = TcpListener::bind("0.0.0.0:465")?;
    let pop = TcpListener::bind("0.0.0.0:995")?;
    let imap = TcpListener::bind("0.0.0.0:993")?;
    let volume = open_volume()
        .inspect_err(|e| eprintln!("mail volume unavailable: {e}"))
        .ok();
    let volume =
        volume.map(|(accounts, store)| (std::sync::Arc::new(accounts), std::sync::Arc::new(store)));
    let pop_volume = volume.clone();
    esp::spawn_worker(c"pop3", 24 * 1024, false, move || {
        for socket in pop.incoming().flatten() {
            let result = pop_keepalive(&socket)
                .and_then(|()| mail_socket(socket))
                .and_then(|mut stream| match &pop_volume {
                    Some((accounts, store)) => {
                        stream
                            ._socket
                            .set_read_timeout(Some(Duration::from_secs(600)))?;
                        homemail::pop3::session(stream, accounts, store)
                    }
                    None => stream.write_all(b"-ERR mail volume unavailable\r\n"),
                });
            if let Err(e) = result {
                eprintln!("POP3 connection ended: {e}")
            }
        }
    })?;
    let web_store = volume.as_ref().map(|(_, s)| s.clone());
    let imap_volume = volume.clone();
    let web_accounts = volume.as_ref().map(|(accounts, _)| accounts.clone());
    thread::Builder::new()
        .name("smtp".into())
        .stack_size(32 * 1024)
        .spawn(move || {
            for socket in smtp.incoming().flatten() {
                let result = mail_socket(socket).and_then(|mut stream| match &volume {
                    Some((accounts, store)) => homemail::smtp::session(stream, accounts, store),
                    None => stream.write_all(b"421 mail volume unavailable\r\n"),
                });
                println!("SMTP stack remaining {} bytes", unsafe {
                    sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut())
                });
                if let Err(e) = result {
                    eprintln!("SMTP connection ended: {e}")
                }
            }
        })?;
    let (connections, sender) = homemail::imap::Connections::new();
    let acceptor = connections.clone();
    esp::spawn_worker(c"imap-accept", 6144, true, move || {
        acceptor.accept(imap, sender)
    })?;
    for _ in 0..3 {
        let pool = connections.clone();
        let volume = imap_volume.clone();
        esp::spawn_worker(c"imap", 24 * 1024, false, move || {
            while let Some(socket) = pool.next() {
                let result = mail_socket(socket).and_then(|mut stream| match &volume {
                    Some((accounts, store)) => {
                        stream
                            ._socket
                            .set_read_timeout(Some(Duration::from_secs(2)))?;
                        homemail::imap::pooled_session(stream, accounts, store, &pool)
                    }
                    None => stream.write_all(b"* BYE mail volume unavailable\r\n"),
                });
                if let Err(e) = result {
                    eprintln!("IMAP connection ended: {e}")
                }
            }
        })?;
    }
    let mut web = homemail::web_config("homemail.local".into());
    web.build = "homemail-morse-20261220";
    web.about.board = "ESP32-S3 N16R8";
    web.about.title = "Home Mail";
    web.ca_der = Some(include_bytes!("../../certs/household-ca.der"));
    let site = miniframework::Site::new(
        web,
        homemail::Web::with_store(web_accounts, web_store),
        board.platform(p.temp_sensor),
    );
    board.serve(site, |_| {})
}
