# housemetrics deployment log

Newest first, then the first installation. MACs and addresses are as they were on each date.

## December 25, 2026: latest framework

App-only update over COM10, app and framework `460d20df33`, 1,720,672 bytes. The board restarted without RST. The strict probe passed.

## October 28, 2026: original collector repurposed

The owner repurposed `80:65:99:f0:7b:68` as the ops.local Angular host.
Its registry is now `apps/ops_web/boards.py`; the obsolete `s2v2` housemetrics
entry was removed. See `apps/ops_web/README.md` for deployment verification.
The current housemetrics board `80:65:99:f0:1c:9c` was not changed.

## October 19, 2026: owner correction, permanent housemetrics.local identity

The owner clarified that one S2 remains the collector and the other will be
repurposed. COM4 was identified by chip MAC `80:65:99:f0:1c:9c` and its exact
partition table. This board now owns **https://housemetrics.local**, at
`192.168.1.157`, under registry `s2`. Registry `s2v2` now reserves the original
`80:65:99:f0:7b:68` for repurposing; its actual firmware was not changed.
Keep that old board offline until its duplicate collector identity is removed.
This supersedes the earlier `housemetrics-v2.local` deployment below.

Reused the existing household CA and housemetrics certificate, existing web
bundle, Wi-Fi build settings and private ops keys. Framework `make check`
passed. Built the `s2` marker/name using the cached `C:/tmp/mfw-s2v2` target directory
(explicit image path used for checks/flash; ordinary future `s2` builds use
`C:/tmp/mfw-s2`). App-only guarded update wrote 1,682,560 bytes at 0x10000;
hash verified, NVS/bootloader/table untouched. No repartitioning or OTA work.

Strict IP and hostname probes passed, including all seven UI assets, CA,
ETags, keep-alive and slow-reader checks. Health at 86 seconds: ok, 34 KiB
free, minimum 29 KiB, largest block 31 KiB, zero allocation failures.
Approval-required restart remains advertised; it was not invoked.
Homelab seeds restored to housemetrics.local; bot settings were not modified.

Image SHA-256: `724c215ed808ffbc1720e76b8f4b480849fe6ba61fec09fdc8dffe24874b404f`.
Private snapshot: `mastomini/mastomini_bots/.local/sprint2-20261019/housemetrics-primary.bin`.
Receipt beside it: `housemetrics.receipt.json`, baseline
`housemetrics.local=6f335bf+`. The git-based build label is unchanged by this
configuration-only rebuild; the image hash distinguishes it. Logs under
`miniframework/.local/housemetrics-name-{build,check,flash}.log`.

## October 19, 2026: Sprint 1/2 replacement collector deployed

Owner attached the metrics board in upload mode. Registry-guarded app-only
update on COM4 verified MAC `80:65:99:f0:1c:9c` and the exact partition table,
then wrote 1,682,592 bytes at `0x10000`; flash hash verification passed.
Bootloader, partition table and NVS were untouched; volatile metrics reset.
The collector is now **https://housemetrics-v2.local**, `192.168.1.157`.
This supersedes the pending identity/registry notes below.

Strict hostname/CA TLS, identity, all seven gzip-only UI assets, ETags,
keep-alive, slow-reader checks and `/ca` passed. Fixed the local boardsafe
asset reader to accept the bundler's inline `raw: b""`; all 34 boardsafe
tests passed. No second flash was needed. Health after one minute: ok,
34 KiB internal free, minimum 30 KiB, largest block 31 KiB, zero allocation
failures, clock set. The action catalog advertises approval-required
`restart-planned`; no action was executed. Loaded soak remains pending.

Image SHA-256: `395e7dce31ad93b3f4335a3d9fb7cf589234aa9443cd831a1c230b95eacfb6b7`.
Receipt: `mastomini/mastomini_bots/.local/sprint2-20261019/housemetrics-v2.receipt.json`;
baseline `housemetrics-v2.local=6f335bf+`. SRE settings were not changed:
its collector/target URLs still need the new hostname where configured.

## October 19, 2026: current physical board and pending safety fix

The deployed collector is now `192.168.1.157`, `housemetrics.local`, on
`80:65:99:f0:1c:9c` (the retired NanaCoin S2 test bank). The original collector
`80:65:99:f0:7b:68` is offline. The October 19 deployment used the primary
housemetrics hostname/config on the replacement board; the `s2v2` registry
profile still describes its earlier test-bed role. Neither registry entry
currently describes both the deployed identity and physical MAC: do not use
them for an update until the replacement's permanent role is decided.
Keep the original collector offline to avoid duplicate `housemetrics.local`.

Sprint 1 now prepares `BOARD=s2v2` as the replacement collector: unique
`housemetrics-v2.local` hostname/certificate, correct `…:1c:9c` MAC, and the
household scrape list (not the old empty test-bed list). This is **not yet
deployed**. Build with `make BOARD=s2v2 firmware`; after the required operator
approval, use the registry-checked app-only update. Then change the SRE
target to `https://housemetrics-v2.local`, verify its strict TLS probe, and
update homelab's live seed list. Do not relabel the primary `s2` MAC.

The old flash guard failed to recognize the bank before that deployment.
The local fix now requires `make flash PORT=COMn CONFIRM_MAC=<physical-MAC>`
and a valid existing table matching the built layout. Empty or unknown
tables are refused, including with `ARGS=--replace-nanacoin`; provisioning
or a layout migration needs a separate reviewed procedure. Prefer app-only
`make update` once the registry accurately matches the deployed board.

No board was flashed or reset while making this fix. Removing the retired
`minicloud.local` managed scrape is also a local change awaiting deployment.
Do not add replacement scrape targets yet: live `/api/v1/series` reports
64/64 series allocated. Review the S2 series/rollup memory budget first.

## October 3 observability update (deployed)

The live collector at `192.168.1.159` already held both its own health and
mastomini-bots series; the old dashboard grouped all of them under `board`.
The deployed UI adds a Board selector and groups by source/host. An embedded,
validated `config/scrapes.json` defines the four household HTTP `/metrics`
targets every 30 seconds and reconciles them on boot without duplicate URLs,
unrelated target deletion or device-token changes. The S2 profile now allows
64 series with 691,200 bytes reserved at capacity, slightly below the old
48-series / 706,560-byte reservation.

Framework desktop scraping also needed a response-framing fix: complete
Content-Length/chunked bodies now finish without waiting for socket closure.
The ESP-IDF client already uses framed reads. The isolated desktop preview
successfully collected all five real bots fields after this correction.

Validation: 49 framework Rust tests plus its doc test, 17 app Rust tests,
11 TypeScript tests, formatting/clippy and Angular build passed. Browser
smoke passed board filtering, charts in all five formats, System, format lab
and Devices, with no console errors. It ran only against the isolated
loopback preview, not the live collector.

S2 app: 1,555,072 / 4,063,232 bytes. Build/check logs and preview UI images
are under `miniframework/.local/observability-*`. See the deployment record
below for the flash and live checks.

### October 3, 2026: configuration and board dashboard deployed

- Owner authorized deployment and entered ROM download mode (hold BOOT,
  tap RST, release BOOT). COM4, `VID_303A&PID_0002`; `read_mac` confirmed
  Housemetrics `80:65:99:f0:7b:68` before writing.
- Reused the already built images with `make flash PORT=COM4`; no further
  compilation. App SHA-256:
  `c8fefe63509fd7ebd83aae3541c55ed0d8e043b6e94363b34092156eb39c6960`.
  Bootloader, partition table and app hashes all verified. The subsequent
  Windows port-disappearance error occurred after verification; the owner
  tapped RST and the app started normally.
- Writes covered `0x1000–0x6fff`, `0x8000–0x8fff`, and
  `0x10000–0x18bfff`. NVS at `0x9000–0xefff` was untouched. Metrics in RAM
  reset as expected. A complete pre-flash token inventory was unavailable
  because the board had entered download mode; the post-flash API has zero
  device records, so token preservation was not independently compared.
- HTTPS verified against the household CA and the exact built leaf
  certificate. Board reports `healthy`, reset `power on`, correct MAC,
  and the new 64-series profile. Startup completed in 3.874 seconds.
  Initial internal heap free 43,543 bytes, PSRAM free 1,346,680 bytes.
- API confirmed all four file-defined targets at 30-second intervals.
  Existing bots target was adopted. Mastomini collected nine fields;
  the live browser Board selector filtered those nine successfully with
  no page errors (`.local/housemetrics-live-board.png`).
- Remaining peer failures at this deployment: bots
  `ESP_ERR_HTTP_CONNECT` (hostname lookup fails; last known IP
  `192.168.1.162` also times out), NanaCoin HTTP 404, Minicloud HTTP 503.
  The NanaCoin and Minicloud route fixes are built but not deployed.
  Do not treat installation of a target as a successful scrape.
- Flash log: `.local/housemetrics-flash-2026-10-03.log`; safe post-flash
  evidence: `.local/hm-deploy-after.json`. The private probe loads the
  existing admin credential locally and never prints it.

## History

### October 2, 2026: first installation

- The attached S2 Mini was assumed (from NanaCoin's `boards.py`) to be
  NanaCoin's second bank. It was not: MAC `80:65:99:f0:7b:68`, an earlier
  plain ESP-IDF app (factory app at `0x10000`, no ledger), silent on its
  serial port. The owner cleared it for housemetrics.
- `tools/flash.sh` had two bugs that only show on hardware: it passed a Git
  Bash path (`/tmp/...`) to Windows Python (and hid the error), and did not
  wait for the loader to re-enumerate between esptool steps. Both fixed;
  the guard stopped before writing each time.
- First flash (build `6403c95+`, 1,486,176 bytes): hashes verified. The board
  ran (the owner used the Format lab), but a watcher looking for the app's
  serial port saw nothing: it filtered out `PID_0002`, which the app also
  uses. Lesson recorded in step 3.
- Owner's Format lab results on the board: for the smallest payloads every
  format is about a tie; from 10/100 rows up JSON is a noticeable loser
  (server time); protobuf wins. **With large payloads the board fell over.**

### October 2, 2026: status light, crash and throughput findings

- Added the status light (POST, startup step codes, health rhythms, Morse;
  `crates/miniframework/src/status.rs`). Flashed (1,495,824 bytes, hashes
  verified). Board up at 192.168.1.159, `status: healthy`, but
  `reset_reason: crash` with 87 s uptime: it had just fallen over.
- **Crash 1, found and reproduced: dynamic gzip.** One request with `?gz=1`
  reboots the board (request dropped, then `uptime 20 s, reset crash`).
  Cause: `miniz_oxide::compress_to_vec` builds its compressor on the stack,
  including a 64 KiB inline buffer; the serving task has a 32 KiB stack.
  The desktop never shows it (megabyte stacks). Fix: compression runs on a
  short-lived helper thread with a 96 KiB PSRAM stack, and is skipped
  (response sent uncompressed) when PSRAM is short; the response copy is now
  fallible (503 instead of an out-of-memory abort).
- Without gzip, the board survived every payload over HTTP: 100, 1000 and
  2000 rows, rows and columns, all five formats (oversized ones get 507:
  JSON past 1000 rows, MessagePack/CBOR at 2000). No reboot.
- **Throughput cap, found:** 1000 rows took 0.6–1.2 s (≈ 57 KB/s).
  `CONFIG_FREERTOS_HZ=100` makes every 1 ms sleep a 10 ms tick, and the
  serving loop slept every turn while sending at most 1 KiB per client per
  turn: < 100 KB/s by construction. That is why bigger formats (JSON) lost so
  clearly. Fix: 1 kHz tick, up to 16 KiB per client per turn, sleep only when
  idle (or every 20 ms under load, for the idle task's watchdog). NanaCoin's
  board loop has the same 10 ms tick and 1 KiB-per-turn design (not changed).
- The app's USB serial console did not enumerate after these boots (no
  `VID_303A` device at all while the board served over Wi-Fi). Not yet
  explained; the sdkconfig has `CONFIG_ESP_CONSOLE_USB_CDC=y`.

### October 2, 2026: gzip and throughput fixes deployed

- Flashed via COM4 (MAC `…:7b:68`, 1,499,088 bytes, hashes verified),
  `CONFIG_FREERTOS_HZ=1000`. After RST it reported `reset_reason: crash` with
  123 s uptime and no other clients: **it crashed once at or just after
  boot**, then ran. Cause unknown (no console, see below).
- **gzip fixed:** `?gz=1` now returns 200 (100 rows: 1.7 KB) without a
  reboot; `heap.psram_min` fell by ~300 KB during compression, as expected.
- **Throughput roughly doubled:** 1000 rows as columns, protobuf 34.5 KB in
  0.50 s (was 0.81 s), JSON 52.8 KB in 0.71 s (was 1.12 s): ~70 KB/s at
  −80 dBm. Not yet split into server time vs. link time.
- **Fresh HTTPS handshakes:** 0.9–3.3 s (curl and Python), TLS 1.2
  ECDHE-RSA-AES256-GCM; the board's own average was 1,021 ms.
- **New bug, reproducible: a new TLS handshake fails after a client drops a
  used connection without a TLS close.** Python: request on connection A,
  close the socket, open connection B → `UNEXPECTED_EOF` during B's
  handshake in 7 of 8 trials (with or without a 0.5 s gap); the board's
  `tls_failures` counts each one; no reboot. curl (which closes cleanly) and
  handshake-only connections never fail. Browsers drop connections like
  this, so this can look like "the board stopped responding". `make bench`
  hits it (its resumed mode). Not yet diagnosed.
- **No USB console at all** while the app runs (no `VID_303A` device), so
  neither the boot crash nor the TLS failures have logs yet.

### October 2, 2026: the board serves its own log

- Added the served log (`/api/v1/log`, `/api/v1/log.txt`, System page) with
  ESP-IDF's C log lines, a health line every minute, TLS failure details,
  and the previous boot's last lines kept in RTC memory.
- Flashed via COM4 (1,521,072 bytes). **First result:** after an RST the
  board crashes once, early. The previous boot's kept log shows it got all
  the way to `housemetrics ready at https://housemetrics.local/` at 3.8 s,
  then crashed with nothing logged and no Rust panic message: a C-level
  fault in the first seconds of serving, only on the first boot after a
  hardware reset. The reboot that follows runs normally.
- The USB console was never missing by accident: Windows reported "USB device
  not recognized" while the app ran (LED healthy). The S2's ROM-based USB CDC
  console does not enumerate on this board. Moved the console to UART0.
- Added core dumps to flash (64 KiB partition carved from the app partition;
  `CONFIG_ESP_COREDUMP_ENABLE_TO_FLASH`). The next boot after a crash logs the
  task, cause, PC and backtrace. Build 1,544,576 bytes; partition table
  changed (NVS untouched), so this flash writes the new table.

### October 2, 2026: core dumps, UART console; both problems gone

- Flashed via COM4 (1,544,576 bytes; new partition table with `coredump`),
  then RST. Booted cleanly (`reset power on`) and **did not crash**: the
  crash after every hardware reset is gone. No core dump was needed.
- **The dropped-connection TLS failures are gone too:** the same Python test
  that failed 7 of 8 times passed 8 of 8, and `make bench` (fresh, resumed
  and warm TLS) ran 96 handshakes with 0 failures and no reboot.
- The only change relevant to both: the console moved from USB (which never
  enumerated) to UART. Likely mechanism, not directly observed: log output
  to the stuck USB console blocked the task writing it (esp-tls logs when a
  peer drops a connection mid-stream; that stalled the TLS task until the
  next client gave up), and the USB console faulted while Windows tried to
  enumerate it after a hardware reset. Watch the served log for any
  `crash report:` line over the next days before calling it settled.
- First board measurements of the format question: see `docs/FORMATS.md`.
  Fresh TLS ~930 ms, resumed ~75 ms; ~135 KB/s over TLS at −78 dBm.
