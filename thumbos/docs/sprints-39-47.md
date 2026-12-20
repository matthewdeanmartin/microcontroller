# Sprints 39–47 · Chonkster and the Shoji desktop

Run the commands below from Git Bash in `thumbos`. Start with `make manager` and open **Accessories**. The newly deployed P4 firmware keeps an ejected card offline across reboots. All the hardware checks here used flash or radio status. Sprint 38, the PC card-reader import, is still parked. Neither stopped media upload was restarted.

## 39 · What the USB cable can do

`make usb-info` checks the known adapter identity without opening a serial session. Windows found the CH343 on COM4. This cable is carrying a UART stream at 921,600 baud. Even an ideal 8N1 stream at that rate carries at most 92,160 bytes/s before protocol overhead. Increasing the baud rate previously left the Windows port stuck. This release keeps it fixed.

Espressif documents [native USB device support on ESP32-P4](https://docs.espressif.com/projects/esp-usb/en/latest/esp32p4/usb_device.html). The remaining question is which physical data connector, if any, this particular board routes to the high-speed PHY. Confirm that with a board diagram or USB enumeration before building a native bulk transport. No native USB speed was measured. Use a PC card reader for a large initial library.

## 40 · Bypass the household router

Use Direct mode with the laptop near the board. The P4 starts on its configured household network. Switching modes interrupts existing network connections. Finish active work and close serial bridges first. Only a local USB control session can change the radio mode.

1. Run `make direct-on`. The board leaves the household network and starts **Chonkster-Direct**, a WPA2 access point for up to three stations. It does not route internet traffic.
2. Join that network manually on the client, using the private password in `.local/media/direct.token` on the build PC. The build generates a separate password. Keep the file out of logs and source control. Existing HTTPS certificates and application credentials still apply.
3. Run `MEDIA_IP=192.168.4.1 make wifi` on the configured Windows client. For a short flash-only latency check use `MEDIA_IP=192.168.4.1 make reuse-bench`. The override changes the connection address while keeping the server identity `chonkster.local`.
4. Run `make direct-off` via USB, or reboot the P4. Rejoin the home network on the client. Check the board address with `make direct-status`.

**Hardware check.** USB control switched the board to 192.168.4.1, a Windows wireless scan saw the SSID, and the board rejoined the home network. The Windows PC stayed on its existing network. Client association, TLS traffic over the direct link and sustained upload rates remain unmeasured.

## 41 · Persistent Transfer Manager

Open **Transfers** or run `make transfers`. Add a file after choosing its destination and transport. Closing the window requests a pause. The next launch restores the list without sending data. Review each destination and select **Resume / Retry** for an interrupted item or **Start queue** for queued work. Media resumes from the board's verified staging offset for that content and library. Ordinary file uploads restart at zero. A missing or changed source can require removal and re-adding.

The manager saves state changes, 4 MiB progress checkpoints and closing state by replacing `%LOCALAPPDATA%\thumbOS\transfers.json` atomically. An interrupted running row becomes paused. Only one manager can own the queue. A damaged queue is left untouched. The saved file contains local paths in plaintext, even when **Show titles** is off. **Remove** and **Clear finished** only edit the queue. Independent command-line jobs do not become queue entries.

## 42 · Storage Cleanup

![Storage Cleanup showing a test revision on flash](cleanup.png)

Open **Storage Cleanup** or run `make cleanup`. Select flash or SD and review an item. A saved Notepad revision can be moved to an unused name at the volume root. To purge a revision or discard a resumable upload, explicitly check **Permanently delete this item** and confirm. Deleting a partial loses its resume point. There is no scheduled cleanup.

The owner-only `POST /maintenance` endpoint lists 24 matching items per page. It recognizes media stages by scope and full digest, and revisions by the format used by Notepad. A mutation rescans the idle, writable drive and checks the selected item's volume, type, filename, size and modification timestamp. The client never supplies a deletion path. The board returned one sample note revision on flash and HTTP 409 for the offline SD. Restore, purge, stale selection, invalid paths, busy and protected drives were exercised in temporary directories. No live files were removed.

## 43 · Reuse HTTPS connections

The desktop data client opts into reuse for bodyless HTTP/1.1 REST reads with `X-ThumbOS-Session: reuse`. The P4 keeps one buffered reader for up to eight requests with a two-second socket read timeout between requests. Every request must authenticate. Errors, changes and explicit close end the session. This avoids holding a worker for each ordinary browser connection. TLS remains enabled throughout. See the measurements below.

## 44 · Household accounts

On the owner desktop, open **Trusted Devices** or run `make devices`. Request pairing from the [browser pairing page](https://chonkster.local:8443/pair). Compare the codes, select or type the account name, then grant a role for that browser. Names use 1–32 ASCII letters, digits, underscores or hyphens and are stored lowercase. Only **matt** can receive the two restricted-library roles. The default grant is shared media for **guest**. Earlier registrations inherit matt for restricted roles and guest otherwise.

Each browser keeps its own permissions. Revoke one device or check the option to revoke all browsers for the named account. An account exists through its approved registrations. There is no password database or separate home folder. The pairing cookie identifies a browser profile. It does not encrypt stored media. [Pairing details and permission table](devices.md).

A temporary Chromium profile paired with the board, retained the account after reload, received the expected flash and owner denials, and lost access on revocation. Run `node tests/pair.cjs --live --offline` with Playwright installed to repeat that test with the SD ejected. The test removes its own registration. Group revocation and invalid grants were checked in fixtures.

## 45 · Restore a desktop

Launch tools from **Accessories**, arrange them, then choose **Save desktop**. The next startup or **Restore desktop** opens saved accessories alongside the household windows. A running accessory is marked **Open**. The launcher stores registered flags in `household.json` and remembers window positions separately. A standalone command such as `make notepad` is independent. [Fusuma](fusuma.md) now hosts these windows in one desktop by default. `make native-manager` selects the original launcher. Restoring an app does not restore unsaved documents or start a transfer.

A Windows test using a separate `SHOJI_HOME` restored Notepad, Settings, Command Window and Transfer Manager, created four placement records and ignored an unregistered flag. Older profiles without an app list still load.

## 46 · Build an accessory

![Drive Inspector showing the live flash volume](inspector.png)

Run `make inspector` for [Drive Inspector](../apps/drive_inspector.rs). It reads volume metadata and root entries, displays usage and counts, and never recurses through the card. The [desktop SDK](../src/sdk.rs) provides a read-only data interface for volumes, entries, system readings and text. The host handles the worker thread, credentials, navigation buttons, refresh, errors and window placement.

To add an app, place a Rust module in `apps/`. For example, a small uptime panel can use this entire module.

```rust
use crate::{sdk::{App, Data, Screen}, transport::Result};

pub const APP: App = App {
    name: "Uptime",
    flag: "--uptime",
    actions: &["Device"],
    render: show,
};

fn show(board: &dyn Data, _: usize) -> Result<Screen> {
    Ok(Screen::new("Chonkster").field("Seconds since boot", board.system()?.uptime_seconds))
}
```

Add `#[path = "../apps/uptime.rs"] mod uptime;` and include `uptime::APP` in `APPS` in `src/sdk.rs`. Use unique flags and at least one action. Rebuild with `make manager`. The launcher reads this registry. A separate Make shortcut also needs the mode in `Makefile` and `scripts/run.sh`. Unit tests can supply a fake `Data` source without hardware. Extensions are trusted Rust compiled into the host. This API does not sandbox third-party code.

## 47 · Resource use and latency

Run `make reuse-bench` with Node, configured local credentials, a reachable board and the existing 69,300-byte flash sample. The test has a 90-second hard stop and an eight-second request timeout. It checks identical response bytes, tests an unauthenticated follow-up on the same socket and compares fresh TLS reads with already connected reads. Each cell below is a median of five paired observations after warm-up, in milliseconds, on the home network.

| Flash read | Fresh 1 | Reused 1 | Fresh 2 | Reused 2 |
|---|---:|---:|---:|---:|
| Volume metadata | 246.0 | 35.4 | 189.5 | 28.7 |
| Root listing | 211.3 | 48.8 | 234.2 | 24.8 |
| Sample file | 490.8 | 163.2 | 413.8 | 129.6 |

A third check confirmed closure on request eight and a 401 with connection closure when the next request omitted credentials. In the first two runs, an established HTTPS connection cut listing latency by 77% and 89%. The earlier [Shoji comparison](accessories.md#37--encrypted-shoji-versus-direct-rest) used different sessions and conditions. Connection setup explains a substantial part of the latency gap. These figures measure short reads, not bulk-write throughput.

The request reader dropped from 16 KiB to 8 KiB per active worker, saving up to 24 KiB across three workers. The listener polls after 10 ms instead of 40 ms, trading more frequent wakeups for lower acceptance latency. Internal free memory moved from 258,751 to 249,847 bytes on the first run and 249,215 to 249,227 on the repeat. The repeat reported a 240,275-byte low-water mark and a 139,264-byte largest block. Free PSRAM was 33,409,772 bytes at all four endpoints. These short samples cannot establish long-term memory stability.

## Release checks and next work

The default test run passed 57 tests and the reduced-feature run passed 30, with overlap. Formatting, Clippy, the browser pairing fixture, both player fixtures and the Windows build passed. The [board log](p4.md) records the app-only deployment. No SD performance tests ran.

Keep bulk import with the PC reader as the next storage task. Verify the native connector and run a small Direct-mode comparison before deciding on more transport work. WebDAV stays on hold and unattended jobs stay last.
