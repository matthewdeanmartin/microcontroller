//! The issue tracker on a PC: `make run-tracker` (API on :8090).
use miniframework::desktop::{serve, DesktopPlatform};
use miniframework::kv::FileKv;
use miniframework::{Config, Site};
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(feature = "bundled-web")]
mod bundle {
    use miniframework::web::Asset;
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
    pub fn assets() -> &'static [Asset] {
        ASSETS
    }
}

fn main() -> std::io::Result<()> {
    miniframework::desktop::init_logging();
    let address = std::env::var("TRACKER_ADDR").unwrap_or_else(|_| "127.0.0.1:8090".into());
    let password = std::env::var("TRACKER_ADMIN_PASSWORD").unwrap_or_else(|_| {
        log::warn!("TRACKER_ADMIN_PASSWORD is not set; the desktop admin password is \"admin\"");
        "admin".into()
    });
    let data =
        PathBuf::from(std::env::var("TRACKER_DATA").unwrap_or_else(|_| ".local/tracker".into()));
    let kv = Arc::new(FileKv::open(data.join("kv"))?);
    let app = issue_tracker::build(&data.join("issues"), kv, &password, true)?;
    #[allow(unused_mut)]
    let mut config = Config::new("issue_tracker", "ops.local");
    #[cfg(feature = "bundled-web")]
    {
        config.assets = bundle::assets();
    }
    let site = Site::new(config, app, DesktopPlatform);
    serve(&site, &address, || {})
}
