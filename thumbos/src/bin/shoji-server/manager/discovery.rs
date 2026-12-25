//! Only resolve registered origins or advertised miniframework HTTPS services.
use super::*;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::{collections::HashMap, thread};
use thumbos::transport::Result;

const SERVICE: &str = "_https._tcp.local.";
const USB_SERIAL: &str = "5CF7152715";

#[derive(Clone, Debug, Default)]
pub(super) enum State {
    #[default]
    Checking,
    Online(String),
    Offline(String),
    Changed(String),
}
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub profile: Profile,
    pub state: State,
}
impl Entry {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            state: State::Checking,
        }
    }
    pub fn online(&self) -> bool {
        matches!(self.state, State::Online(_))
    }
}
pub(super) fn usb_port() -> Option<String> {
    serialport::available_ports()
        .ok()?
        .into_iter()
        .find_map(|p| {
            if let serialport::SerialPortType::UsbPort(info) = p.port_type
                && info.vid == 0x1a86
                && info.pid == 0x55d3
                && info.serial_number.as_deref() == Some(USB_SERIAL)
            {
                Some(p.port_name)
            } else {
                None
            }
        })
}
pub(super) fn discover() -> HashMap<String, String> {
    let mut found = HashMap::new();
    let Ok(daemon) = ServiceDaemon::new() else {
        return found;
    };
    if let Ok(events) = daemon.browse(SERVICE) {
        let end = Instant::now() + Duration::from_secs(3);
        while let Ok(event) = events.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if let ServiceEvent::ServiceResolved(info) = event {
                let host = info
                    .get_hostname()
                    .trim_end_matches('.')
                    .to_ascii_lowercase();
                if info.get_port() == 443
                    && host.ends_with(".local")
                    && host
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
                    && info.get_property_val_str("about") == Some("/.well-known/miniframework")
                    && let Some(ip) = info
                        .get_addresses_v4()
                        .iter()
                        .find(|ip| ip.is_private() || ip.is_link_local())
                {
                    found.insert(format!("https://{host}"), ip.to_string());
                }
            }
        }
        let _ = daemon.stop_browse(SERVICE);
    }
    let _ = daemon.shutdown();
    found
}
#[derive(Deserialize)]
struct Identity {
    app: String,
    wifi: Wifi,
}
#[derive(Deserialize)]
struct Wifi {
    mac: String,
}
fn catalog_app(doc: &serde_json::Value) -> Result<(&str, Kind)> {
    let app = doc["app"].as_str().ok_or("Missing application name")?;
    let served = suite::served::endpoint(doc, "shoji").is_some();
    let kind = match Kind::network(app) {
        Some(Kind::Party) if !served => {
            return Err("Party does not advertise a Shoji interface yet.".into());
        }
        Some(k) => k,
        None if served => Kind::Published,
        _ => return Err("No Shoji interface for this app".into()),
    };
    Ok((app, kind))
}
fn inspect(origin: &str, ip: Option<&str>) -> Result<Profile> {
    let client = remote::client_at(origin, ip, admin::CA)?;
    // Prefer the board catalogue. Older services can still use the built-in adapters.
    let about = client
        .get(format!("{origin}/.well-known/miniframework"))
        .timeout(Duration::from_secs(18))
        .send()
        .ok()
        .filter(|r| r.status().is_success())
        .and_then(|r| {
            let peer = r.remote_addr().map(|a| a.ip());
            let doc: serde_json::Value =
                serde_json::from_reader(std::io::Read::take(r, 65536)).ok()?;
            if doc["schema"] != "miniframework.about/1" {
                return None;
            }
            Some((doc, peer))
        });
    let (kind, mac, peer, published) = if let Some((doc, peer)) = about {
        let (app, kind) = catalog_app(&doc)?;
        (
            kind,
            doc["board"]["mac"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase(),
            peer,
            if suite::served::endpoint(&doc, "shoji").is_some() {
                doc["title"]
                    .as_str()
                    .unwrap_or(app)
                    .chars()
                    .take(48)
                    .collect()
            } else {
                String::new()
            },
        )
    } else {
        let response = client
            .get(format!("{origin}/api/v1/sys"))
            .timeout(Duration::from_secs(18))
            .send()?
            .error_for_status()?;
        let peer = response.remote_addr().map(|a| a.ip());
        let id: Identity = serde_json::from_reader(std::io::Read::take(response, 65536))?;
        let kind = Kind::network(&id.app)
            .filter(|k| *k != Kind::Party)
            .ok_or("No Shoji adapter for this app")?;
        (kind, id.wifi.mac.to_ascii_lowercase(), peer, String::new())
    };
    if mac.len() != 17
        || !mac
            .split(':')
            .all(|s| s.len() == 2 && u8::from_str_radix(s, 16).is_ok())
    {
        return Err("Invalid board identity".into());
    }
    Ok(Profile {
        origin: origin.into(),
        published,
        mac,
        kind,
        ip: peer,
        reopen: false,
    })
}
fn checked(expected: Profile, mut actual: Profile) -> Entry {
    if expected.kind == Kind::Bots && actual.kind == Kind::Sre {
        actual.kind = Kind::Bots;
    }
    if expected.kind != actual.kind || (!expected.mac.is_empty() && expected.mac != actual.mac) {
        return Entry {
            profile: expected,
            state: State::Changed(format!(
                "Found {} · {}. Check the device before replacing this connection.",
                actual.kind.title(),
                actual.mac
            )),
        };
    }
    let peer = actual.ip.map_or_else(|| "HTTPS".into(), |i| i.to_string());
    Entry {
        profile: Profile {
            reopen: expected.reopen,
            ..actual
        },
        state: State::Online(peer),
    }
}
pub(super) fn scan(ctx: Context, profiles: Vec<Profile>) -> Receiver<Entry> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        if let Some(p) = profiles.iter().find(|p| p.kind == Kind::Files) {
            let state = usb_port().map_or_else(
                || {
                    thumbos::player::file_address()
                        .map(|ip| State::Online(format!("Wi-Fi {ip}")))
                        .unwrap_or_else(|_| State::Offline("Check Chonkster Wi-Fi or USB.".into()))
                },
                State::Online,
            );
            let _ = tx.send(Entry {
                profile: p.clone(),
                state,
            });
            ctx.request_repaint();
        }
        let mut found = discover();
        let mut grouped: HashMap<String, Vec<Profile>> = HashMap::new();
        for p in profiles.into_iter().filter(|p| p.kind != Kind::Files) {
            grouped.entry(p.origin.clone()).or_default().push(p);
        }
        for origin in found.keys().take(16) {
            grouped.entry(origin.clone()).or_default();
        }
        for (origin, expected) in grouped {
            let hint = found
                .remove(&origin)
                .or_else(|| expected.iter().find_map(|p| p.ip).map(|ip| ip.to_string()));
            let tx = tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let result = inspect(&origin, hint.as_deref()).or_else(|err| {
                    if hint.is_some() && !expected.is_empty() {
                        inspect(&origin, None)
                    } else {
                        Err(err)
                    }
                });
                if expected.is_empty() {
                    if let Ok(p) = result {
                        if p.kind == Kind::Sre {
                            let mut bots = p.clone();
                            bots.kind = Kind::Bots;
                            let _ = tx.send(checked(bots, p.clone()));
                        }
                        let _ = tx.send(checked(p.clone(), p));
                    }
                } else {
                    for profile in expected {
                        let entry = match &result {
                            Ok(actual) => checked(profile, actual.clone()),
                            Err(e) => Entry {
                                profile,
                                state: State::Offline(e.to_string()),
                            },
                        };
                        let _ = tx.send(entry);
                    }
                }
                ctx.request_repaint();
            });
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_recognizes_a_new_service_without_an_adapter() {
        let mut doc =
            serde_json::json!({"app":"garden","links":[{"rel":"shoji","href":"/garden/ui"}]});
        assert_eq!(catalog_app(&doc).unwrap(), ("garden", Kind::Published));
        doc["links"][0]["href"] = "//other/garden".into();
        assert!(catalog_app(&doc).is_err());
        doc["app"] = "party".into();
        assert!(catalog_app(&doc).is_err());
        doc["app"] = "homemail".into();
        assert_eq!(catalog_app(&doc).unwrap().1, Kind::Mail);
    }
    #[test]
    #[ignore = "Read-only live catalog check against the selected household board"]
    fn live_public_screen_identity() {
        let origin = std::env::var("SHOJI_SERVICE").unwrap();
        let p = inspect(&origin, std::env::var("SHOJI_SERVICE_IP").ok().as_deref()).unwrap();
        assert!(!p.published.is_empty());
        if let Some(saved) = Settings::default()
            .profiles
            .into_iter()
            .find(|s| s.origin == origin)
        {
            assert!(checked(saved, p).online());
        }
    }
    #[test]
    fn new_address_is_allowed_but_a_new_board_or_app_is_blocked() {
        let mut p = Settings::default().profiles.remove(1);
        let before = p.clone();
        p.ip = Some(IpAddr::from([192, 168, 1, 17]));
        assert!(checked(before.clone(), p.clone()).online());
        p.kind = Kind::Sre;
        assert!(!checked(before.clone(), p.clone()).online());
        p.kind = before.kind;
        p.mac = "12:34:56:78:ab:cd".into();
        assert!(!checked(before, p).online());
    }
    #[test]
    fn profiles_preserve_identity_and_only_accept_https_origins() {
        let mut settings = Settings::default();
        let p = &mut settings.profiles[1];
        let key = p.key();
        p.reopen = true;
        p.ip = Some(IpAddr::from([192, 168, 1, 48]));
        let json = serde_json::to_string(&settings).unwrap();
        let saved: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(saved.profiles[1].key(), key);
        assert!(saved.profiles[1].reopen);
        assert!(valid_origin("https://files.local:8443"));
        for url in [
            "http://files.local",
            "https://user:secret@files.local",
            "https://files.local/path",
            "https://files.local?token=value",
        ] {
            assert!(!valid_origin(url));
        }
    }
    #[test]
    #[ignore = "uses connected household boards"]
    fn live_registry() {
        let profiles = Settings::default().profiles;
        let count = profiles.len();
        let mut ok = 0;
        for entry in scan(Context::default(), profiles) {
            println!("{:?} {:?}", entry.profile.kind, entry.state);
            if entry.online() {
                ok += 1;
            }
        }
        assert!(ok >= count);
    }
}
