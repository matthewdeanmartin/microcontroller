//! A generic household issue tracker on miniframework: a REST API with
//! per-reporter tokens, dedup by fingerprint, and issues kept in an
//! append-only journal on disk (the SD card on a board). Destined for
//! `ops.local`; nothing in it is specific to the SRE bot.
pub mod api;
pub mod auth;
pub mod messages;
pub mod store;
pub mod tracker;
pub mod updates;

pub use api::App;

use miniframework::kv::Kv;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The app, with its issues from `dir` and its tokens from `kv`.
pub fn build(
    dir: &Path,
    kv: Arc<dyn Kv>,
    password: &str,
    allow_http: bool,
) -> std::io::Result<App> {
    let (store, loaded) = store::Store::open(dir)?;
    log::info!(
        "{} issues loaded{}",
        loaded.issues.len(),
        if loaded.cut > 0 {
            " (a torn journal tail was cut)"
        } else {
            ""
        }
    );
    Ok(App {
        tracker: Mutex::new(tracker::Tracker::open(store, loaded.issues, loaded.next_id)),
        auth: auth::Auth::load(kv, password, allow_http),
        updates: None,
    })
}

/// Both bundled UI and the separate ops.local frontend use bearer auth.
/// Allow only the two intended frontend origins; do not enable wildcard CORS.
pub fn site_config(host: impl Into<String>) -> miniframework::Config {
    let mut config = miniframework::Config::new("issue_tracker", host);
    config.about.title = "Issue Tracker";
    config.about.links = shoji_ui::LINKS;
    config
        .origins
        .extend(["http://ops.local".into(), "https://ops.local".into()]);
    config.cors_methods = "GET, POST, PUT, PATCH, DELETE, OPTIONS";
    config
}

#[cfg(test)]
mod cors_tests {
    use super::*;
    use miniframework::{desktop::DesktopPlatform, http, kv::MemKv, site::Scratch, Site};

    #[test]
    fn split_frontend_preflight_auth_errors_and_origin_rejection() {
        let dir = std::env::temp_dir().join(format!("tracker-cors-{}", std::process::id()));
        let app = build(
            &dir,
            Arc::new(MemKv::default()),
            "cors-test-password",
            false,
        )
        .unwrap();
        let site = Site::new(site_config("ops-api.local"), app, DesktopPlatform);
        let call = |method: &str, origin: &str, extra: &str| {
            let raw = format!("{method} /api/v1/whoami HTTP/1.1\r\nHost: ops-api.local\r\nOrigin: {origin}\r\n{extra}\r\n");
            let request = http::parse(raw.as_bytes(), 16384).unwrap().unwrap();
            let mut scratch = Scratch::new(128 * 1024);
            let mut response = site.respond(&request, true, &mut scratch);
            let mut bytes = Vec::new();
            while !response.next().is_empty() {
                let next = response.next();
                let len = next.len();
                bytes.extend_from_slice(next);
                response.advance(len);
            }
            String::from_utf8(bytes).unwrap()
        };
        for origin in [
            "http://ops.local",
            "https://ops.local",
            "https://ops-api.local",
        ] {
            let preflight = call("OPTIONS", origin, "Access-Control-Request-Method: PATCH\r\nAccess-Control-Request-Headers: authorization,content-type\r\n");
            assert!(preflight.starts_with("HTTP/1.1 204"), "{preflight}");
            assert!(preflight.contains(&format!("Access-Control-Allow-Origin: {origin}\r\n")));
            assert!(preflight.contains("GET, POST, PUT, PATCH, DELETE, OPTIONS"));
            assert!(preflight.contains("Access-Control-Allow-Headers: Authorization, Content-Type"));
            let unauthorized = call("GET", origin, "");
            assert!(unauthorized.starts_with("HTTP/1.1 401"));
            assert!(unauthorized.contains(&format!("Access-Control-Allow-Origin: {origin}\r\n")));
            let signed_in = call(
                "GET",
                origin,
                "Authorization: Bearer cors-test-password\r\n",
            );
            assert!(signed_in.starts_with("HTTP/1.1 200"), "{signed_in}");
            assert!(signed_in.contains("\"scope\":\"admin\""));
        }
        let denied = call(
            "GET",
            "https://ops.local.attacker.example",
            "Authorization: Bearer cors-test-password\r\n",
        );
        assert!(denied.starts_with("HTTP/1.1 403"));
        assert!(!denied.contains("Access-Control-Allow-Origin:"));
        drop(site);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
