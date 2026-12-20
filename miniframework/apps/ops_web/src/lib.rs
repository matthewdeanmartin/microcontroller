//! Static tracker frontend. Issues, authentication and updates live on ops-api.local.
use miniframework::{Config, Reply, Request, Service};

pub struct App;

impl Service for App {
    fn handle(&self, _req: &Request<'_>, _reply: &mut Reply<'_>) {}
}

pub fn config() -> Config {
    let mut config = Config::new("ops_web", "ops.local");
    config.build = option_env!("OPS_WEB_BUILD").unwrap_or("dev");
    #[cfg(feature = "bundled-web")]
    {
        mod bundle {
            use miniframework::web::Asset;
            include!(concat!(env!("OUT_DIR"), "/assets.rs"));
            pub fn assets() -> &'static [Asset] {
                ASSETS
            }
        }
        config.assets = bundle::assets();
    }
    config.ca_der = Some(include_bytes!("../certs/household-ca.der"));
    config
}

#[cfg(all(test, feature = "bundled-web"))]
mod tests {
    use super::*;
    use miniframework::{desktop::DesktopPlatform, http, site::Scratch, Site};

    #[test]
    fn serves_frontend_but_never_handles_tracker_mutations() {
        let site = Site::new(config(), App, DesktopPlatform);
        for secure in [false, true] {
            for (method, path, expected) in [
                ("GET", "/", 200),
                ("GET", "/issues/1", 200),
                ("GET", "/api/v1/whoami", 404),
                ("POST", "/api/v1/issues", 404),
                ("POST", "/api/v1/ota", 404),
            ] {
                let raw = format!("{method} {path} HTTP/1.1\r\nHost: ops.local\r\nAccept-Encoding: gzip\r\nContent-Length: 0\r\n\r\n");
                let req = http::parse(raw.as_bytes(), 4096).unwrap().unwrap();
                let mut scratch = Scratch::new(4096);
                let response = site.respond(&req, secure, &mut scratch);
                assert_eq!(response.status, expected, "{method} {path}");
            }
        }
    }
}
