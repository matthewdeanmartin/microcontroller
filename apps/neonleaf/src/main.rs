use miniframework::Site;
use neonleaf::{
    web::{self, App},
    Reader,
};
use std::sync::{Arc, Mutex};

#[cfg(not(target_os = "espidf"))]
fn main() -> std::io::Result<()> {
    use miniframework::desktop::{serve, DesktopPlatform};
    let r = Reader::open(
        std::env::var_os("NEONLEAF_SIM").map_or_else(|| ".local/sim".into(), Into::into),
    )
    .map_err(std::io::Error::other)?;
    let app = App(
        Arc::new(Mutex::new(r)),
        include_str!("../.local/sim-owner.sha256"),
    );
    println!("Neonleaf http://127.0.0.1:3188/");
    serve(
        &Site::new(web::config(), app, DesktopPlatform),
        "127.0.0.1:3188",
        || {},
    )
}
#[cfg(target_os = "espidf")]
mod panel;
#[cfg(target_os = "espidf")]
mod radio;
#[cfg(target_os = "espidf")]
fn main() {
    if let Err(e) = boot() {
        miniframework::esp::fail(&e.to_string())
    }
}
#[cfg(target_os = "espidf")]
fn boot() -> Result<(), miniframework::esp::Error> {
    use esp_idf_svc::hal::peripherals::Peripherals;
    use miniframework::esp::{self, BoardConfig};
    esp::init();
    // boardsafe refuses to install an image without this board's marker.
    esp::board_marker("NEONLEAF-BOARD:s3:neonleaf.local;");
    let p = Peripherals::take()?;
    panel::mount()?;
    let state = Arc::new(Mutex::new(
        Reader::open("/data".into()).map_err(std::io::Error::other)?,
    ));
    let lcd = state.clone();
    std::thread::Builder::new()
        .stack_size(48 * 1024)
        .spawn(move || {
            if let Err(e) = panel::run(lcd, p.pins, p.spi2, p.i2c0) {
                eprintln!("Panel stopped: {e}")
            }
        })?;
    let mut cfg = BoardConfig::s3(
        include_str!(concat!(env!("OUT_DIR"), "/SSID")),
        include_str!(concat!(env!("OUT_DIR"), "/PASSWORD")),
        "neonleaf",
    );
    cfg.instance = "Neonleaf";
    cfg.cert_pem = concat!(include_str!("../certs/neonleaf.crt"), "\0").as_bytes();
    cfg.key_pem = concat!(include_str!("../certs/neonleaf.key"), "\0").as_bytes();
    cfg.ca_pem = Some(concat!(include_str!("../certs/household-ca.crt"), "\0").as_bytes());
    cfg.wait_for_wifi = false;
    // The display and USB buffers compete with the Wi-Fi driver for internal
    // SRAM. Serve on the existing 32 KiB main stack, keeping flash writes
    // on internal memory. Put the TLS worker and sampler on PSRAM.
    cfg.app_core = None;
    cfg.psram_stacks = true;
    let board = esp::start(cfg, p.modem)?;
    state.lock().unwrap().use_nvs(board.kv("neonleaf")?);
    let app = App(state.clone(), include_str!("../.local/owner.sha256"));
    let mut config = web::config();
    config.ca_der = Some(include_bytes!("../certs/household-ca.der"));
    let site = Site::new(config, app, board.platform(p.temp_sensor));
    let mut radio = radio::Radio::default();
    board.serve(site, move |_| radio.tick(&state))
}
