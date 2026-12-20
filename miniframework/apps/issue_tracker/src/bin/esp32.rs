//! issue_tracker firmware for `ops-api.local`, on the ESP32-S3 N16R8
//! DevKitC-1 with its GPIO48 RGB status LED. Build with
//! `make tracker-firmware`; read DEPLOY.md before flashing.
#[cfg(not(target_os = "espidf"))]
compile_error!("build the firmware with `make tracker-firmware` (Xtensa target, --features esp32)");

use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::sys;
use miniframework::esp::ota::{self as esp_ota, EspSlot};
use miniframework::esp::{self, BoardConfig, Led};
use miniframework::mux::Limits;
use miniframework::Site;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const HOSTNAME: &str = match option_env!("TRACKER_HOSTNAME") {
    Some(h) => h,
    None => "ops-api",
};

mod bundle {
    use miniframework::web::Asset;
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
    pub fn assets() -> &'static [Asset] {
        ASSETS
    }
}

/// boardsafe refuses to write an image whose marker names another board
/// (see boards.py). build.rs makes it from TRACKER_HOSTNAME.
#[used]
static BOARD_MARKER: &str = env!("TRACKER_MARKER");

/// Mounts the `storage` partition at /data (FAT on wear levelling),
/// formatting it on the very first boot.
fn mount_storage() -> Result<(), std::io::Error> {
    let config = sys::esp_vfs_fat_mount_config_t {
        format_if_mount_failed: true,
        max_files: 4,
        allocation_unit_size: 4096,
        ..Default::default()
    };
    let mut handle: sys::wl_handle_t = sys::WL_INVALID_HANDLE as sys::wl_handle_t;
    let err = unsafe {
        sys::esp_vfs_fat_spiflash_mount_rw_wl(
            c"/data".as_ptr(),
            c"storage".as_ptr(),
            &config,
            &mut handle,
        )
    };
    if err != sys::ESP_OK {
        return Err(std::io::Error::other(format!("mount /data: error {err}")));
    }
    let (mut total, mut free) = (0u64, 0u64);
    unsafe { sys::esp_vfs_fat_info(c"/data".as_ptr(), &mut total, &mut free) };
    log::info!(
        "storage mounted at /data: {} KiB free of {} KiB",
        free / 1024,
        total / 1024
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        esp::fail(&e.to_string());
    }
}

fn run() -> Result<(), esp::Error> {
    esp::init();
    let peripherals = Peripherals::take()?;
    let board = esp::start(
        BoardConfig {
            ssid: env!("TRACKER_WIFI_SSID"),
            password: env!("TRACKER_WIFI_PASSWORD"),
            hostname: HOSTNAME,
            instance: "issue tracker",
            cert_pem: concat!(include_str!(concat!(env!("OUT_DIR"), "/server.crt")), "\0")
                .as_bytes(),
            key_pem: concat!(include_str!(concat!(env!("OUT_DIR"), "/server.key")), "\0")
                .as_bytes(),
            ca_pem: Some(concat!(include_str!("../../certs/household-ca.crt"), "\0").as_bytes()),
            limits: Limits::small_board(),
            psram_stacks: true,
            network_core: None,
            app_core: None,
            serve_stack: 32 * 1024,
            wait_for_wifi: true,
            ntp_server: None,
            saved_wifi: None,
            setup_network: None,
            force_setup: false,
            mdns_https_path: "/",
            // N16R8 WS2812: POST/reset codes, startup faults and healthy Morse.
            led: Some(Led::ws2812(peripherals.pins.gpio48, [0, 0, 24], "ops-api")),
        },
        peripherals.modem,
    )?;
    // OTA drills (spec/OTA.md, OTA-2): `make tracker-ota-drill DRILL=...`
    // builds an image that must roll back by itself. Never set otherwise.
    if option_env!("TRACKER_DRILL") == Some("panic") {
        panic!("OTA drill: this image crashes at boot");
    }
    mount_storage()?;
    let kv = Arc::new(board.kv("it")?);
    let mut app = issue_tracker::build(
        Path::new("/data/issues"),
        kv,
        env!("TRACKER_ADMIN_PASSWORD"),
        false,
    )?;
    app.updates = Some(issue_tracker::updates::Updates {
        app: "issue_tracker",
        // The same marker a new image must carry: this board, this host.
        marker: BOARD_MARKER.to_string(),
        chip: "esp32s3",
        chip_id: Some(9),
        keys: option_env!("TRACKER_OTA_PUBKEY")
            .and_then(miniframework::ota::parse_key)
            .into_iter()
            .collect(),
        max_size: 0x300000,
        version: format!(
            "{}+{}",
            env!("CARGO_PKG_VERSION"),
            option_env!("TRACKER_BUILD").unwrap_or("dev")
        ),
        slot: Box::new(|| Box::new(EspSlot::default())),
        installed: Box::new(|| esp_ota::restart_soon(Duration::from_secs(2))),
        state: Box::new(|| {
            let (slot, trial) = esp_ota::running();
            (esp_ota::available(), slot, trial)
        }),
        last: Default::default(),
    });
    // A new image is kept only after a healthy minute; otherwise it rolls back.
    esp_ota::confirm_when_healthy(Duration::from_secs(60), || {
        option_env!("TRACKER_DRILL") != Some("unhealthy")
    });
    let mut config = issue_tracker::site_config(format!("{HOSTNAME}.local"));
    config.assets = bundle::assets();
    config.ca_der = Some(include_bytes!("../../certs/household-ca.der"));
    config.proto_package = "issue_tracker";
    config.build = option_env!("TRACKER_BUILD").unwrap_or("dev");
    let site = Site::new(config, app, board.platform(peripherals.temp_sensor));
    board.serve(site, |_| {})
}
