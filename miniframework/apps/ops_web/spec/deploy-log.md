# ops_web deployment log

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
