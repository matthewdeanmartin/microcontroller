pub mod accounts;
pub mod imap;
pub mod message;
pub mod pop3;
pub mod smtp;
pub mod store;

mod api;
mod setup;
pub use setup::Web;
pub fn web_config(host: String) -> miniframework::Config {
    let mut cfg = miniframework::Config::new("homemail", host);
    cfg.origins.clear();
    cfg.body_limit = 65536;
    cfg.app_paths = &["/setup", "/mail-api"];
    cfg.assets = include!(concat!(env!("OUT_DIR"), "/assets.rs"));
    cfg
}
