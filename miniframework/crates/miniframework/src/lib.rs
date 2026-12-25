//! miniframework: small web apps served from ESP32 boards.
//!
//! An app is a [`Service`] (your API) plus a bundled Angular site. The
//! framework supplies the rest: a nonblocking HTTP/HTTPS connection loop
//! sized for a 2 MiB board, five wire formats from one schema
//! ([`message!`]), optional gzip, static files, the household-CA trust page,
//! system information, a key-value store and an HTTP client, with the same
//! code running on the desktop for development.
//!
//! Start with `docs/RECIPES.md` and the `housemetrics` app.
#![deny(unsafe_code)]
#![cfg_attr(not(all(feature = "esp32", target_os = "espidf")), forbid(unsafe_code))]
pub mod about;
pub mod captive;
#[cfg(feature = "draw")]
pub mod draw;
pub mod events;
pub mod fetch;
#[cfg(feature = "http2")]
pub mod h2;
#[cfg(any(test, all(feature = "esp32", target_os = "espidf")))]
mod handoff;
pub mod http;
pub mod incidents;
pub mod influx;
pub mod kv;
pub mod logbuf;
pub mod mux;
#[cfg(feature = "oauth")]
pub mod oauth;
#[cfg(feature = "ops")]
pub mod ops;
#[cfg(feature = "ops")]
pub mod ops_actions;
#[cfg(feature = "ota")]
pub mod ota;
#[cfg(feature = "pin")]
pub mod pin;
#[cfg(feature = "ops")]
pub mod planned_restart;
#[cfg(feature = "queue")]
pub mod queue;
#[cfg(feature = "rate-limit")]
pub mod rate_limit;
#[cfg(any(test, all(feature = "esp32", target_os = "espidf")))]
mod retained_log;
pub mod rgb_status;
#[cfg(feature = "session")]
pub mod session;
pub mod site;
#[cfg(feature = "records")]
pub mod slots;
pub mod source;
pub mod status;
pub mod sys;
#[cfg(feature = "records")]
pub mod table;
#[cfg(any(test, all(feature = "tls", feature = "esp32", target_os = "espidf")))]
mod tls_config;
pub mod web;
#[cfg(feature = "wifi-setup")]
pub mod wifi_setup;
pub mod wire;

#[cfg(not(target_os = "espidf"))]
pub mod desktop;

#[cfg(all(feature = "esp32", target_os = "espidf"))]
#[allow(unsafe_code)] // Reviewed ESP-IDF ABI boundary.
pub mod esp;

pub use site::{ApiError, Config, Cors, Reply, Request, Service, Site};
pub use wire::{Encode, Format, Message, Writer};

use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static STARTED: OnceLock<Instant> = OnceLock::new();

/// Milliseconds since the process (or board) started serving. Runners call
/// it at startup so it counts from boot.
pub fn uptime_ms() -> u64 {
    STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Unix time in ms, or `None` while the clock is unset (a board before
/// SNTP has answered reports 1970).
pub fn wall_ms() -> Option<u64> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    // 2024-01-01: anything earlier is an unsynchronized clock.
    (ms >= 1_704_067_200_000).then_some(ms)
}
