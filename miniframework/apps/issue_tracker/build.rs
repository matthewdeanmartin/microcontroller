//! Firmware settings come from the environment or, failing that, from
//! gitignored `.env` files (this directory, then `miniframework/`, then the
//! file named by `MINIFRAMEWORK_ENV`). Values are never printed.
use std::path::{Path, PathBuf};

/// Reads `KEY=value` / `KEY = "value"` lines (dotenv and Python config
/// syntax: comments, optional `export`, quotes).
fn parse(text: &str, want: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != want {
            continue;
        }
        let value = value.trim();
        let unquoted = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')));
        let value = match unquoted {
            Some(v) => v.to_string(),
            None => value.split('#').next().unwrap_or("").trim().to_string(),
        };
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

/// Names accepted for each setting; other household apps' Wi-Fi names are
/// accepted so one `.env` serves every board.
fn aliases(key: &str) -> &'static [&'static str] {
    match key {
        "TRACKER_WIFI_SSID" => &[
            "TRACKER_WIFI_SSID",
            "MINIFRAMEWORK_WIFI_SSID",
            "WIFI_SSID",
            "MASTOMINI_WIFI_SSID",
            "NANACOIN_WIFI_SSID",
        ],
        "TRACKER_WIFI_PASSWORD" => &[
            "TRACKER_WIFI_PASSWORD",
            "MINIFRAMEWORK_WIFI_PASSWORD",
            "WIFI_PASSWORD",
            "MASTOMINI_WIFI_PASSWORD",
            "NANACOIN_WIFI_PASSWORD",
        ],
        "TRACKER_ADMIN_PASSWORD" => &["TRACKER_ADMIN_PASSWORD"],
        "TRACKER_HOSTNAME" => &["TRACKER_HOSTNAME"],
        "TRACKER_BUILD" => &["TRACKER_BUILD", "HOUSEMETRICS_BUILD"],
        _ => &[],
    }
}

const KEYS: [&str; 5] = [
    "TRACKER_WIFI_SSID",
    "TRACKER_WIFI_PASSWORD",
    "TRACKER_ADMIN_PASSWORD",
    "TRACKER_HOSTNAME",
    "TRACKER_BUILD",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_BUNDLED_WEB").is_some() {
        let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let assets = root.join(".embuild/web/assets.rs");
        assert!(
            assets.exists(),
            "bundled-web needs the Angular bundle: run `make tracker-web` first"
        );
        println!("cargo:rerun-if-changed={}", assets.display());
        let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        std::fs::copy(&assets, out.join("assets.rs")).unwrap();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("espidf") {
        return;
    }
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // The certificate and the board marker follow the hostname.
    println!("cargo:rerun-if-env-changed=TRACKER_HOSTNAME");
    let host = std::env::var("TRACKER_HOSTNAME").unwrap_or_else(|_| "ops-api".into());
    for ext in ["crt", "key"] {
        let source = root.join(format!("certs/{host}.{ext}"));
        println!("cargo:rerun-if-changed={}", source.display());
        std::fs::copy(&source, out.join(format!("server.{ext}")))
            .unwrap_or_else(|_| panic!("no {}: run `make tracker-certs`", source.display()));
    }
    println!("cargo:rustc-env=TRACKER_MARKER=ISSUE_TRACKER-BOARD:ops:{host}.local;");

    #[cfg(feature = "esp32")]
    embuild::espidf::sysenv::output();

    // The household's update key, public half only (`make ota-key`). Without
    // it the firmware runs but refuses every network update.
    println!("cargo:rerun-if-env-changed=TRACKER_OTA_PUBKEY");
    println!("cargo:rerun-if-env-changed=TRACKER_DRILL");
    let pub_file = root.join("../../.local/ota/ota.pub");
    println!("cargo:rerun-if-changed={}", pub_file.display());
    match std::env::var("TRACKER_OTA_PUBKEY")
        .ok()
        .or_else(|| std::fs::read_to_string(&pub_file).ok())
    {
        Some(key) => println!("cargo:rustc-env=TRACKER_OTA_PUBKEY={}", key.trim()),
        None => println!(
            "cargo:warning=no OTA public key ({}): network updates will be refused",
            pub_file.display()
        ),
    }

    println!("cargo:rerun-if-env-changed=MINIFRAMEWORK_ENV");
    let mut files: Vec<PathBuf> = vec![root.join(".env"), root.join("../../.env")];
    if let Some(extra) = std::env::var_os("MINIFRAMEWORK_ENV") {
        files.push(PathBuf::from(extra));
    }
    let sources: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            println!("cargo:rerun-if-changed={}", path.display());
            Some((path, text))
        })
        .collect();
    for key in KEYS {
        println!("cargo:rerun-if-env-changed={key}");
        if let Some(value) = aliases(key).iter().find_map(|k| std::env::var(k).ok()) {
            println!("cargo:rustc-env={key}={value}");
            continue;
        }
        let found = sources.iter().find_map(|(path, text)| {
            aliases(key)
                .iter()
                .find_map(|name| parse(text, name))
                .map(|value| (path.as_path(), value))
        });
        if let Some((path, value)) = found {
            let shown: &Path = path.strip_prefix(&root).unwrap_or(path);
            println!("cargo:warning={key} taken from {}", shown.display());
            println!("cargo:rustc-env={key}={value}");
        }
    }
}
