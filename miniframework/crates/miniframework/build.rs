//! `mf_dual_core` on chips with a second core (ESP32, ESP32-S3, ESP32-P4), so the
//! board runner can name `Core::Core1` only where it exists.
//!
//! Also records which commits a firmware image was built from (see `source.rs`).
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(mf_dual_core)");
    println!("cargo:rerun-if-env-changed=TARGET");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.starts_with("xtensa-esp32s3-")
        || target.starts_with("xtensa-esp32-")
        || target == "riscv32imafc-esp-espidf"
    {
        println!("cargo:rustc-cfg=mf_dual_core");
    }

    // Firmware only: a desktop rebuild for every commit would cost time and prove nothing.
    println!("cargo:rerun-if-env-changed=MFW_APP_DIR");
    println!("cargo:rerun-if-env-changed=CARGO_WORKSPACE_DIR");
    let (mut app, mut framework) = ("desktop".to_string(), "desktop".to_string());
    if target.ends_with("-espidf") {
        // Firmware scripts name the app's directory, some of them for esp-idf-sys.
        app = std::env::var("MFW_APP_DIR")
            .or_else(|_| std::env::var("CARGO_WORKSPACE_DIR"))
            .ok()
            .and_then(|dir| source(Path::new(&dir)))
            .unwrap_or_else(|| "unknown".into());
        framework =
            source(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|| "unknown".into());
    }
    println!("cargo:rustc-env=MFW_SOURCE=MFW-SOURCE:{app}:{framework};");
}

/// The commit `dir` is at, with `+` if what it builds from has uncommitted changes.
fn source(dir: &Path) -> Option<String> {
    let repo = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?);
    // In the microcontroller repo only the project's own folder counts; an app
    // with its own repo is built from several folders of it (server and site).
    let scope = if repo.join("miniframework").is_dir() {
        let prefix = git(dir, &["rev-parse", "--show-prefix"])?;
        repo.join(prefix.split('/').next().unwrap_or_default())
    } else {
        repo.clone()
    };
    let logs = git(dir, &["rev-parse", "--git-path", "logs/HEAD"])?;
    for watched in [
        dir.join(logs),
        dir.join("src"),
        dir.join("Cargo.toml"),
        dir.join("Cargo.lock"),
        dir.join(".embuild/web/assets.rs"),
    ] {
        println!("cargo:rerun-if-changed={}", watched.display());
    }
    let commit = git(dir, &["rev-parse", "--short=10", "HEAD"])?;
    // Documentation is not part of an image.
    let changed = git(
        &scope,
        &["status", "--porcelain", "--", ".", ":(exclude)*.md"],
    )?;
    Some(format!(
        "{commit}{}",
        if changed.is_empty() { "" } else { "+" }
    ))
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
