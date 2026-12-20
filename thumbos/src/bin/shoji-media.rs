use reqwest::blocking::Client;
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};
use thumbos::{
    media,
    player::{self, BASE, setting},
    sync::sync_file,
    transport::Result,
};
fn sync(client: Option<&Client>, public: bool) -> Result<()> {
    let source = env::var_os("MEDIA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\github\NAS_MEDIA"));
    let source = if public {
        source.join("Public")
    } else {
        source
    };
    let token = setting(if public {
        "write.token"
    } else {
        "matt-write.token"
    })?;
    println!(
        "Library: {}",
        if public {
            "Public · only the Public subfolder"
        } else {
            "matt · Restricted"
        }
    );
    let only = env::var_os("MEDIA_FILE");
    let mut count = 0;
    let mut entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_cached_key(|e| {
        std::cmp::Reverse(e.metadata().map(|m| m.len()).unwrap_or_default())
    });
    for entry in entries {
        if only.as_ref().is_some_and(|name| *name != entry.file_name())
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        let path = entry.path();
        if path.to_str().and_then(media::mime).is_none() {
            continue;
        }
        if !public
            && path
                .parent()
                .unwrap()
                .join("Public")
                .join(entry.file_name())
                .try_exists()?
        {
            eprintln!(
                "Skipping top-level name also present in Public. The Public copy uses its own sync."
            );
            continue;
        }
        let len = entry.metadata()?.len();
        if !(1..=i32::MAX as u64).contains(&len) {
            eprintln!("Skipping {len}-byte video. Supported size is 1–2147483647 bytes.");
            continue;
        }
        count += 1;
        println!("Syncing video {count} ({len} bytes)");
        sync_file(client, &token, &path, |_| true)?;
    }
    if count == 0 {
        return Err("No supported videos in MEDIA_DIR".into());
    }
    println!("Library synchronized. {count} video(s). No deletions.");
    Ok(())
}
fn main() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("media-sync-usb") => sync(None, false),
        Some("media-sync-public-usb") => sync(None, true),
        Some("media-sync" | "sync") => sync(Some(&player::connect()?), false),
        Some("media-sync-public") => sync(Some(&player::connect()?), true),
        Some("media-info") => {
            player::connect()?;
            let ip = setting("address")?;
            let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/media");
            let cert = fs::read(folder.join("cert.der"))?;
            let fingerprint = Sha256::digest(cert)
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(":");
            println!("Chonkster   {BASE}/  ({ip})");
            println!("SHA-256     {fingerprint}");
            println!("Use the Windows player for automatic certificate validation.");
            println!("Use matt for the restricted library or viewer for public media.");
            println!(
                "Restricted password file   {}",
                folder.join("matt.token").display()
            );
            Ok(())
        }
        mode => {
            let port = env::var("MEDIA_PORT")
                .unwrap_or_else(|_| {
                    if matches!(mode, Some("media-public" | "media-serve-public")) {
                        "3114".into()
                    } else {
                        "3112".into()
                    }
                })
                .parse()?;
            let url = player::launch_library(
                port,
                !matches!(mode, Some("media-public" | "media-serve-public")),
            )?;
            println!("Shoji Media Player   {url}");
            println!("Press Ctrl+C to close the local player.");
            if !matches!(mode, Some("media-serve" | "media-serve-public")) {
                webbrowser::open(&url)?;
            }
            loop {
                std::thread::park();
            }
        }
    }
}
