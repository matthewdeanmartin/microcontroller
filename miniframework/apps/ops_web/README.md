# ops.local Angular host

The ESP32-S2 Mini at MAC `80:65:99:f0:7b:68` serves the tracker Angular bundle
over HTTP and HTTPS. It replaces the original housemetrics collector; the
current collector remains `80:65:99:f0:1c:9c` at housemetrics.local.

The browser calls `https://ops-api.local` directly. The S2 has no tracker
database, admin password, API proxy or OTA upload handler. The S3 still
bundles Angular as well, for comparison. Both certificates use the existing
household CA. Phones must trust that CA for the HTTPS API requests to work,
even when opening the frontend over HTTP.

The S2 retains the collector's 4 MiB partition layout, with a single factory
app slot and a coredump partition. Assets are compiled into flash; the
standard small-board connection limits and PSRAM TLS stacks are used.
Runtime logs are available at `/api/v1/log.txt`; the S2 console uses UART0,
so USB disappearing after the ROM loader resets is expected.

The GPIO 15 status LED is enabled. Slow blinking means Wi-Fi is joining;
the healthy pattern spells `ops_web` in Morse followed by three slow blinks.
Rapid blinking reports a stalled server; repeating numbered blinks report
a startup failure. These are the framework's existing S2 diagnostic patterns.

From Git Bash in miniframework:

```sh
make test-ops-web
make ops-web-firmware
make run-ops-web  # local frontend preview on 127.0.0.1:8091
```

USB updates use `tools/boardsafe` with registry `apps/ops_web/boards.py`,
board `s2`, and the detected port. Put the board in download mode first
(hold BOOT, tap RST, release BOOT). The writer verifies chip, MAC, exact
partition layout and embedded image marker before writing only the app.
If it does not start after the watchdog reset, tap RST without BOOT.

`bench/fmtbench/tracker_split_smoke.py` tests the actual Angular bundle
against a disposable desktop tracker through loopback HTTP/TLS proxies.
It checks both intended frontend origins, browser CORS, sign-in and PATCH
preflight/error responses. Its docstring explains how to start the local
servers. Its local TLS exception does not replace a strict boardsafe live probe.

## Deployment: 2026-10-28

Owner authorized replacement of whatever was on the attached S2. COM4 was
identified as ESP32-S2FNR2 with 4 MiB flash and 2 MiB PSRAM, matching the MAC
above. The partition table matched this app's layout. Boardsafe wrote
1,455,280 bytes at 0x10000 and esptool reported `Hash of data verified`, then
requested a watchdog reset. NVS and boot metadata were preserved.

Build: `c0a598a+-20261028140756`.
Firmware SHA-256:
`54d8791dff0cea818a23d11cc8966c0390ae1df52fd909347c072318a868cca1`.

Boot metadata/NVS (64 KiB) and the first two 512 KiB flash chunks were saved
under `apps/issue_tracker/.local/backups/ops-s2-20261028/`. Larger reads stalled;
there is **no complete old-firmware backup**. Replacement was explicitly
authorized independently of backup availability.

App Rust tests/clippy/fmt, framework `make check`, the firmware build, and
the split-host Chromium smoke passed. After the owner reset/power-cycled it,
ops.local joined at 192.168.1.159 with RSSI -72 dBm and no disconnects.
Initial internal heap free/minimum was 45,815/42,827 bytes and PSRAM free
1,840,284 bytes. The strict boardsafe probe passed CA/hostname TLS validation,
identity, all 7 exact assets, gzip/406 handling, ETags, keep-alive, slow-reader
checks, and the served CA certificate.

The initial build accidentally disabled the supported status LED. The owner
requested its restoration; the corrected source enables the framework's
`Led::s2_mini` on GPIO 15. The corrected build
`c0a598a+-20261028141443` was flashed through the same guarded app-only path
on COM4; 1,455,584 bytes written and the flash hash verified. SHA-256:
`cc20081292094efdf68839eaa3003966ec8309728f4e8416a57e217082f2eb34`.
Live `/api/v1/sys` confirms this build at 192.168.1.159 with `status: healthy`,
RSSI -73, zero disconnects/rejections/TLS failures, and internal heap
free/minimum 44,827/41,591 bytes. App tests, clippy and fmt passed again.
The corrected build also passed the strict boardsafe HTTPS probe with all
7 exact assets, ETags, keep-alive and slow-reader checks.

The physical ops-api.local board was still unreachable, so a live two-board
workflow remains unverified. The hostname split is not yet evidence that
the original intermittent transfer stalls are fixed.
