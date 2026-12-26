#[cfg(not(target_os = "espidf"))]
fn main() -> std::io::Result<()> {
    use miniframework::{
        desktop::{serve, DesktopPlatform},
        fetch::PlainFetch,
        Site,
    };
    use std::{fs, path::Path, time::Duration};
    let dir = Path::new(".local/sim");
    let digest = fs::read_to_string(".local/sim-owner.sha256")?;
    let mut peers = PlainFetch::default();
    if let Ok(cert) = fs::read("certs/household-ca.der") {
        peers.roots.push(cert);
    }
    let public = PlainFetch {
        timeout: Duration::from_secs(20),
        ..Default::default()
    };
    let app = tsukumogami::web::App::start(
        dir,
        digest,
        Box::new(peers),
        Box::new(public),
        Box::new(miniframework::kv::FileKv::open(dir.join("credentials"))?),
    )
    .map_err(std::io::Error::other)?;
    let site = Site::new(tsukumogami::web::config(), app, DesktopPlatform);
    println!("Tsuku · http://127.0.0.1:3187/");
    serve(&site, "127.0.0.1:3187", || {})
}
#[cfg(target_os = "espidf")]
fn main() {
    if let Err(e) = boot() {
        miniframework::esp::fail(&e.to_string());
    }
}
#[cfg(target_os = "espidf")]
fn boot() -> Result<(), miniframework::esp::Error> {
    use esp_idf_svc::hal::peripherals::Peripherals;
    use miniframework::{
        esp::{self, BoardConfig},
        Site,
    };
    use tsukumogami::{board, web};
    esp::init();
    // boardsafe refuses to install an image without this board's marker.
    esp::board_marker("TSUKUMOGAMI-BOARD:p4:tsuku.local;");
    let p = Peripherals::take()?;
    let mut cfg = BoardConfig::p4(
        include_str!(concat!(env!("OUT_DIR"), "/SSID")),
        include_str!(concat!(env!("OUT_DIR"), "/PASSWORD")),
        "tsuku",
    );
    cfg.instance = "Tsukumogami";
    cfg.cert_pem = concat!(include_str!("../certs/tsuku.crt"), "\0").as_bytes();
    cfg.key_pem = concat!(include_str!("../certs/tsuku.key"), "\0").as_bytes();
    cfg.ca_pem = Some(board::CA);
    cfg.psram_stacks = true;
    cfg.serve_stack = 64 * 1024;
    let board = esp::start(cfg, p.modem)?;
    board::mount()?;
    let app = web::App::start(
        std::path::Path::new("/data"),
        include_str!("../.local/owner.sha256").into(),
        Box::new(board::Local),
        Box::new(board.fetch_public()),
        Box::new(board.kv("tsuku")?),
    )
    .map_err(std::io::Error::other)?;
    // The local speech task receives neither credentials nor agent state.
    unsafe {
        extern "C" {
            fn tsuku_ears_start();
        }
        tsuku_ears_start();
    }
    let mut config = web::config();
    config.ca_der = Some(include_bytes!("../certs/household-ca.der"));
    let site = Site::new(config, app, board.platform(p.temp_sensor));
    board.serve(site, |_| {})
}
