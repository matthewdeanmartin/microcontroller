//! The board's half of [`crate::ota`]: the spare app slot, and the trial
//! boot that keeps a new image only once it has proved itself.
//!
//! Needs a partition table with `otadata` and two app slots, and a
//! bootloader built with `CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE=y`. Without
//! them [`available`] is false and nothing here touches flash.
use crate::ota::Slot;
use crate::status::SIGNALS;
use esp_idf_svc::sys;
use std::io;
use std::time::Duration;

/// `OTA_WITH_SEQUENTIAL_WRITES` (a C macro bindgen does not carry): erase
/// one sector at a time as data arrives, so the serving loop never stalls
/// for a whole-slot erase.
const SEQUENTIAL: usize = usize::MAX - 1;

fn err(code: sys::esp_err_t, what: &str) -> io::Error {
    io::Error::other(format!("{what}: error {code}"))
}

/// The slot an update would be written to, if this board can update.
fn spare() -> Option<&'static sys::esp_partition_t> {
    unsafe { sys::esp_ota_get_next_update_partition(std::ptr::null()).as_ref() }
}

/// True when the table has a spare app slot and `otadata`.
pub fn available() -> bool {
    spare().is_some()
        && unsafe {
            !sys::esp_partition_find_first(
                sys::esp_partition_type_t_ESP_PARTITION_TYPE_DATA,
                sys::esp_partition_subtype_t_ESP_PARTITION_SUBTYPE_DATA_OTA,
                std::ptr::null(),
            )
            .is_null()
        }
}

fn label(p: *const sys::esp_partition_t) -> String {
    unsafe { p.as_ref() }
        .map(|p| {
            let bytes: Vec<u8> = p
                .label
                .iter()
                .take_while(|c| **c != 0)
                .map(|c| *c as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        })
        .unwrap_or_default()
}

/// The running slot's name (`ota_0`) and whether it is still on trial.
pub fn running() -> (String, bool) {
    let p = unsafe { sys::esp_ota_get_running_partition() };
    let mut state: sys::esp_ota_img_states_t = 0;
    let pending = unsafe { sys::esp_ota_get_state_partition(p, &mut state) } == sys::ESP_OK
        && state == sys::esp_ota_img_states_t_ESP_OTA_IMG_PENDING_VERIFY;
    (label(p), pending)
}

/// The spare app slot, written sector by sector.
#[derive(Default)]
pub struct EspSlot {
    handle: Option<sys::esp_ota_handle_t>,
}

impl Slot for EspSlot {
    fn begin(&mut self, size: u64) -> io::Result<()> {
        let part = spare().ok_or_else(|| io::Error::other("this board has no spare app slot"))?;
        if size > u64::from(part.size) {
            return Err(io::Error::other(format!(
                "{size} bytes; the slot holds {}",
                part.size
            )));
        }
        let mut handle: sys::esp_ota_handle_t = 0;
        let code = unsafe { sys::esp_ota_begin(part, SEQUENTIAL, &mut handle) };
        if code != sys::ESP_OK {
            return Err(err(code, "esp_ota_begin"));
        }
        self.handle = Some(handle);
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let handle = self.handle.ok_or_else(|| io::Error::other("not begun"))?;
        let code = unsafe { sys::esp_ota_write(handle, bytes.as_ptr().cast(), bytes.len()) };
        if code != sys::ESP_OK {
            return Err(err(code, "esp_ota_write"));
        }
        Ok(())
    }

    fn commit(&mut self) -> io::Result<()> {
        let handle = self
            .handle
            .take()
            .ok_or_else(|| io::Error::other("not begun"))?;
        // Validates the image (structure and its own SHA-256 appendix).
        let code = unsafe { sys::esp_ota_end(handle) };
        if code != sys::ESP_OK {
            return Err(err(code, "esp_ota_end"));
        }
        let part = spare().ok_or_else(|| io::Error::other("the spare slot vanished"))?;
        let code = unsafe { sys::esp_ota_set_boot_partition(part) };
        if code != sys::ESP_OK {
            return Err(err(code, "esp_ota_set_boot_partition"));
        }
        log::warn!("update written to {}; it boots next, on trial", label(part));
        Ok(())
    }

    fn abort(&mut self) {
        if let Some(handle) = self.handle.take() {
            unsafe { sys::esp_ota_abort(handle) };
        }
    }
}

/// Restarts after `delay`, from another task, so the answer that says
/// "installed" reaches the browser first.
pub fn restart_soon(delay: Duration) {
    let _ = super::spawn_worker(c"mf-ota-restart", 4096, false, move || {
        std::thread::sleep(delay);
        log::warn!("restarting into the update");
        unsafe { sys::esp_restart() };
    });
}

/// On a trial boot: after `after`, keeps the image if Wi-Fi is up, the
/// serving loop is turning and `healthy()` agrees; otherwise rolls back and
/// restarts. A crash or power cut before then rolls back in the bootloader.
/// Does nothing on a committed image. Call once, after `serve` starts
/// (or before; it waits).
pub fn confirm_when_healthy(after: Duration, healthy: fn() -> bool) {
    let (slot, pending) = running();
    if !pending {
        return;
    }
    log::warn!(
        "{slot} is on trial: it is kept if healthy in {} s",
        after.as_secs()
    );
    // Writes otadata: an internal-RAM stack (flash writes stop PSRAM).
    let spawned = super::spawn_worker(c"mf-ota-trial", 4096, false, move || {
        std::thread::sleep(after);
        let h = SIGNALS.health(false);
        if h.wifi && h.turning && healthy() {
            let code = unsafe { sys::esp_ota_mark_app_valid_cancel_rollback() };
            log::warn!("update kept ({slot}); rollback cancelled (code {code})");
        } else {
            log::error!(
                "update failed its trial (wifi {}, serving {}); rolling back",
                h.wifi,
                h.turning
            );
            unsafe { sys::esp_ota_mark_app_invalid_rollback_and_reboot() };
        }
    });
    if let Err(e) = spawned {
        log::error!("could not start the trial check ({e}); the update stays on trial");
    }
}
