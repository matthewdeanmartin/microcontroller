//! Minimal accessory. This module has no GUI, credentials or transport details.
use crate::{
    sdk::{App, Data, Screen},
    transport::Result,
};

pub const APP: App = App {
    name: "Drive Inspector",
    flag: "--inspector",
    actions: &["Internal flash", "SD card"],
    render: inspect,
};
fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64;
    let mut unit = "bytes";
    for next in ["KiB", "MiB", "GiB", "TiB"] {
        if value < 1024.0 {
            break;
        }
        unit = next;
        value /= 1024.0;
    }
    format!("{value:.2} {unit}  ({bytes} bytes)")
}
fn inspect(board: &dyn Data, action: usize) -> Result<Screen> {
    let volume = ["/flash", "/sd"][action];
    let d = board.volume(volume)?;
    let screen = Screen::new(format!("{}  ·  {volume}", APP.actions[action]));
    if !d.mounted {
        return Ok(screen.field("State", "Ejected"));
    }
    let rows = board.entries(volume)?;
    let folders = rows.iter().filter(|r| r.folder).count();
    let largest = rows
        .iter()
        .filter(|r| !r.folder)
        .map(|r| r.bytes)
        .max()
        .unwrap_or(0);
    Ok(screen
        .field(
            "Access",
            if d.read_only {
                "Read only"
            } else {
                "Read and write"
            },
        )
        .field("Used", size(d.capacity.saturating_sub(d.free)))
        .field("Available", size(d.free))
        .field("Root folders", folders)
        .field("Root files", rows.len() - folders)
        .field("Largest root file", size(largest)))
}
