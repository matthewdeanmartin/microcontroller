//! Dedicated S2 static host for the tracker Angular bundle.
use esp_idf_svc::hal::peripherals::Peripherals;
use miniframework::esp::{self, BoardConfig, Led};
use miniframework::mux::Limits;
use miniframework::Site;

#[used]
static BOARD_MARKER: &str = env!("OPS_WEB_MARKER");

fn main() {
    if let Err(error) = run() {
        esp::fail(&error.to_string());
    }
}

fn run() -> Result<(), esp::Error> {
    esp::init();
    let peripherals = Peripherals::take()?;
    let board = esp::start(
        BoardConfig {
            ssid: env!("OPS_WEB_WIFI_SSID"),
            password: env!("OPS_WEB_WIFI_PASSWORD"),
            hostname: "ops",
            instance: "ops Angular frontend",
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
            led: Some(Led::s2_mini(peripherals.pins.gpio15, "ops_web")?),
        },
        peripherals.modem,
    )?;
    let site = Site::new(
        ops_web::config(),
        ops_web::App,
        board.platform(peripherals.temp_sensor),
    );
    board.serve(site, |_| {})
}
