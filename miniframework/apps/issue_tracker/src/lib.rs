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
