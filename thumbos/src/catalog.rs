//! Public service information only. This module has no handles to files,
//! sessions, device grants or the media index.
use serde_json::{Value, json};

pub fn document(path: &str, mac: &str, uptime_ms: u64) -> Option<Value> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    match path {
        "/.well-known/miniframework" => Some(json!({
            "schema":"miniframework.about/1","app":"thumbos","title":"Chonkster",
            "description":"Household file and media server","version":env!("CARGO_PKG_VERSION"),
            "build":"p4-catalog-1","framework":"ThumbOS","transports":["https"],
            "board":{"model":"Chonkster","chip":"ESP32-P4","mac":mac,"hostname":"chonkster.local",
                     "cores":2,"flash_bytes":33554432,"hardware":["sd-slot","sensor:temperature"]},
            "uptime_ms":uptime_ms,"status":"online",
            "links":[
                {"rel":"home","href":"/"},
                {"rel":"files","href":"/api/v1/"},
                {"rel":"shoji","href":"/shoji/info"},
                {"rel":"shoji-files","href":"/shoji/v1"},
                {"rel":"health","href":"/.well-known/ops/health"}
            ]
        })),
        "/.well-known/ops/health" => Some(json!({
            "app":"thumbos","status":"ok","scope":"HTTPS listener","uptime_ms":uptime_ms
        })),
        "/shoji/info" => {
            let controls = if query == "page=access" {
                json!([
                    {"kind":"text","label":"Files","value":"Choose File Manager in Program Manager. USB works without Wi-Fi."},
                    {"kind":"text","label":"Browser","value":"Open https://chonkster.local:8443/api/v1/ and sign in for one volume."},
                    {"kind":"text","label":"Media","value":"Open Media Player to play a video. Access depends on your account."}
                ])
            } else {
                json!([
                    {"kind":"text","label":"Server","value":"Chonkster · ESP32-P4"},
                    {"kind":"text","label":"Uptime","value":format!("{} h {} min {} s",uptime_ms/3600000,uptime_ms/60000%60,uptime_ms/1000%60)},
                    {"kind":"text","label":"Hardware address","value":mac},
                    {"kind":"text","label":"Services","value":"USB and HTTPS file management, media playback and transfers"}
                ])
            };
            Some(
                json!({"schema":"shoji.ui/1","heading":"Chonkster","account":"",
                "navigation":[{"kind":"link","method":"GET","label":"Server","target":"?page=home"},
                {"kind":"link","method":"GET","label":"Access","target":"?page=access"}],
                "controls":controls}),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogue_keeps_native_and_private_routes_outside_public_dispatch() {
        let doc = |path| document(path, "aa:bb:cc:dd:ee:ff", 12345);
        let about = doc("/.well-known/miniframework").unwrap();
        let find = |rel: &str| {
            about["links"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["rel"] == rel)
                .unwrap()["href"]
                .as_str()
                .unwrap()
        };
        assert_eq!(doc(find("health")).unwrap()["uptime_ms"], 12345);
        assert_eq!(doc(find("shoji")).unwrap()["schema"], "shoji.ui/1");
        for path in [
            find("shoji-files"),
            find("files"),
            "/api/media",
            "/devices",
            "/maintenance",
            "/video/test",
            "/shoji/info/../v1",
        ] {
            assert!(doc(path).is_none());
        }
    }
}
