use miniframework::desktop::{serve, DesktopPlatform};
use miniframework::Site;

fn main() -> std::io::Result<()> {
    miniframework::desktop::init_logging();
    let address = std::env::var("OPS_WEB_ADDR").unwrap_or_else(|_| "127.0.0.1:8091".into());
    let site = Site::new(ops_web::config(), ops_web::App, DesktopPlatform);
    serve(&site, &address, || {})
}
