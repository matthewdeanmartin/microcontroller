//! What the build scripts of miniframework apps share: firmware settings from
//! the environment or a gitignored `.env`, the TLS certificate, the web
//! bundle and (feature `fonts`) glyph atlases. Values are never printed.
//!
//! An app's `build.rs` still calls `embuild::espidf::sysenv::output()`
//! itself: only the crate that links the firmware may.
use std::path::{Path, PathBuf};

#[cfg(feature = "fonts")]
pub mod fonts;

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
}

pub fn out() -> PathBuf {
    PathBuf::from(std::env::var("OUT_DIR").unwrap())
}

/// Building for a board, not the desktop?
pub fn firmware() -> bool {
    std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("espidf")
}

fn feature(name: &str) -> bool {
    std::env::var_os(format!("CARGO_FEATURE_{name}")).is_some()
}

/// Reads `KEY=value` / `KEY = "value"` lines (comments, optional `export`,
/// quotes). Empty values count as absent.
pub fn parse(text: &str, want: &str) -> Option<String> {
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

/// Copies the certificate and key of this build's hostname
/// (`<PREFIX>_HOSTNAME`, else `default_host`) to `OUT_DIR/server.crt` and
/// `.key`. With the app's `https` feature off, missing files become empty
/// ones, because plain-HTTP builds still compile the paths.
pub fn certificate(prefix: &str, default_host: &str) {
    for cert in ["certs/household-ca.crt", "certs/household-ca.der"] {
        println!("cargo:rerun-if-changed={}", root().join(cert).display());
    }
    if !feature("ESP32") {
        return;
    }
    let variable = format!("{prefix}_HOSTNAME");
    println!("cargo:rerun-if-env-changed={variable}");
    let host = std::env::var(variable).unwrap_or_else(|_| default_host.into());
    for ext in ["crt", "key"] {
        let source = root().join(format!("certs/{host}.{ext}"));
        println!("cargo:rerun-if-changed={}", source.display());
        let target = out().join(format!("server.{ext}"));
        if source.exists() {
            std::fs::copy(&source, target).unwrap();
        } else if feature("HTTPS") {
            panic!("no {}: run `make certs`", source.display());
        } else {
            std::fs::write(target, "").unwrap();
        }
    }
}

/// With the app's `bundled-web` feature, copies `.embuild/web/assets.rs`
/// (from `tools/bundle-web.mjs`) to `OUT_DIR`.
pub fn bundled_web() {
    if !feature("BUNDLED_WEB") {
        return;
    }
    let assets = root().join(".embuild/web/assets.rs");
    assert!(
        assets.exists(),
        "bundled-web needs the Angular bundle: run `make web` first"
    );
    println!("cargo:rerun-if-changed={}", assets.display());
    std::fs::copy(&assets, out().join("assets.rs")).unwrap();
}

/// Where firmware settings come from: the environment, then the `.env` of
/// the app, its repo, the file named by `MINIFRAMEWORK_ENV`, and the
/// household.
pub struct Settings {
    files: Vec<(PathBuf, String)>,
    compiled: Vec<String>,
}

impl Settings {
    /// `household`: the household-wide `.env`, relative to the app.
    pub fn load(household: &str) -> Self {
        println!("cargo:rerun-if-env-changed=MINIFRAMEWORK_ENV");
        let mut paths = vec![root().join(".env"), root().join("../.env")];
        paths.extend(std::env::var_os("MINIFRAMEWORK_ENV").map(PathBuf::from));
        paths.push(root().join(household));
        let files = paths
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(&path).ok()?;
                println!("cargo:rerun-if-changed={}", path.display());
                Some((path, text))
            })
            .collect();
        Self {
            files,
            compiled: Vec::new(),
        }
    }

    /// Makes `key` readable with `option_env!`, from itself or the first of
    /// `aliases` that is set. False when none is.
    pub fn compile_in(&mut self, key: &str, aliases: &[&str]) -> bool {
        let names = || std::iter::once(key).chain(aliases.iter().copied());
        for name in names() {
            println!("cargo:rerun-if-env-changed={name}");
        }
        let from_file = || {
            let (path, value) = self
                .files
                .iter()
                .find_map(|(path, text)| Some((path, names().find_map(|n| parse(text, n))?)))?;
            let base = root();
            let shown: &Path = path.strip_prefix(&base).unwrap_or(path);
            println!("cargo:warning={key} taken from {}", shown.display());
            Some(value)
        };
        let value = names()
            .find_map(|n| std::env::var(n).ok())
            .or_else(from_file);
        let Some(value) = value else { return false };
        println!("cargo:rustc-env={key}={value}");
        self.compiled.push(key.into());
        true
    }

    /// `<PREFIX>_WIFI_SSID` and `_PASSWORD`, `_HOSTNAME`, `_BUILD` and
    /// `_SETUP_CODE`: what every board app reads.
    pub fn board(&mut self, prefix: &str) {
        for (name, aliases) in [
            ("WIFI_SSID", &["MINIFRAMEWORK_WIFI_SSID", "WIFI_SSID"][..]),
            (
                "WIFI_PASSWORD",
                &["MINIFRAMEWORK_WIFI_PASSWORD", "WIFI_PASSWORD"][..],
            ),
            ("HOSTNAME", &[]),
            ("BUILD", &[]),
            ("SETUP_CODE", &[]),
        ] {
            self.compile_in(&format!("{prefix}_{name}"), aliases);
        }
        // Without Wi-Fi the firmware can only fail at boot, and the compiler
        // then removes the whole app as dead code: an image that looks fine.
        for name in ["WIFI_SSID", "WIFI_PASSWORD"] {
            let key = format!("{prefix}_{name}");
            assert!(
                self.compiled.contains(&key),
                "{key} is not set: put it (or {name}) in the app's .env or the environment"
            );
        }
    }

    /// Whether any of the `.env` files sets `name`.
    pub fn mentions(&self, name: &str) -> bool {
        self.files
            .iter()
            .any(|(_, text)| parse(text, name).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn env_lines() {
        let text = concat!(
            "# A=no\nexport A = \"two words # kept\"\nB='x'\n",
            "C=plain # comment\nD=\nD=later\nAB=1\n"
        );
        assert_eq!(parse(text, "A").as_deref(), Some("two words # kept"));
        assert_eq!(parse(text, "B").as_deref(), Some("x"));
        assert_eq!(parse(text, "C").as_deref(), Some("plain"));
        assert_eq!(parse(text, "D").as_deref(), Some("later"));
        assert_eq!(parse(text, "E"), None);
    }
}
