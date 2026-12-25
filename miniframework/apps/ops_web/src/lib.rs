//! Static tracker frontend. Issues, authentication and updates live on ops-api.local.
use miniframework::{Config, Reply, Request, Service};

pub struct App;

impl Service for App {
    fn handle(&self, req: &Request<'_>, reply: &mut Reply<'_>) {
        if (req.method, req.path) != ("GET", shoji_ui::PATH) {
            return;
        }
        let mut screen = shoji_ui::Screen::new(
            "Operations · Web host",
            &[("Overview", "?page=home"), ("Web files", "?page=assets")],
        );
        let cfg = config();
        if req.param("page").as_deref() == Some("assets") {
            for file in cfg.assets.iter().take(32) {
                screen.text(file.path, format!("{} bytes compressed", file.gzip.len()));
            }
        } else {
            screen.text("Host", "ops.local");
            screen.text("Build", cfg.build);
            screen.text(
                "Uptime",
                format!("{} seconds", miniframework::uptime_ms() / 1000),
            );
            screen.text("Bundled files", cfg.assets.len());
            screen.text(
                "Issue tracker",
                "Open https://ops.local/ in a browser. Issues and sign-in require ops-api.local.",
            );
        }
        reply.wire(req, &screen);
    }
}

pub fn config() -> Config {
    let mut config = Config::new("ops_web", "ops.local");
    config.about.title = "Operations web host";
    config.about.links = shoji_ui::LINKS;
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
                ("GET", shoji_ui::PATH, 200),
                ("GET", "/api/v1/shoji?page=assets", 200),
                ("POST", shoji_ui::PATH, 404),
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
