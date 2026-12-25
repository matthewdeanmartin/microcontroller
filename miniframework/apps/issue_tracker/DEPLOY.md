# Deploy the issue tracker to ops-api.local

## December 20, 2026 · Board-served Issue Tracker

COM14 identified the active S3 as `a4:cb:8f:d5:21:88`. The signed 1,864,122-byte update bundle installed version `0.1.0+865aba3+-20261220143511` from ota_1 into ota_0. The trial minute passed. The strict web probe matched seven assets, the Windows Shoji viewer followed all three filters and the existing SRE integration still passed. The single issue was visible before and after. No test writes were made to the live tracker.

Find the read-only screen through the catalogue's `shoji` link. It uses the same public issue data as the existing GET routes. The list shows ten issues at a time, sorted by the tracker's own update order. Details preview up to 1,500 characters of description and the five latest updates, up to 500 characters each. Open the web interface for unabridged text and authenticated changes.

## Headless status LED enabled (2026-10-31)

The owner reported that the migrated screen-board image left the N16R8 dark.
Enabled the existing framework `Led::ws2812` on GPIO48, blue `[0, 0, 24]`,
with healthy Morse phrase `ops-api`. POST/reset flashes, startup-step failure
codes, amber Wi-Fi joining and red degraded/stalled patterns are provided by
the existing framework task. No framework changes were needed. **The owner
confirmed visible blinking after deployment**, establishing GPIO48 for this
specific board (some DevKitC-1 revisions instead use GPIO38).

Signed OTA deployed build `c0a598a+-20261031215009`, 1,852,864-byte firmware,
SHA-256 `e0dad8ea45aee0e1146a0c96ed9c136075126d840bbc13c3b307ddc310ca3351`.
The one-minute health trial passed and `ota_1` was kept (`trial: false`).
The log confirms `Status WS2812 pixel` and healthy phrase `ops-api`;
`/api/v1/sys` now reports `status: healthy`. Internal free/minimum heap after
startup was 180,515/178,163 bytes; PSRAM free was 8,066,292 bytes. The existing
pixel task uses a 6 KiB PSRAM stack; no custom animation buffers were added.

`make test-tracker`, `UV_NO_BUILD=1 make check`, firmware/image checks and the
strict HTTPS probe all passed (seven exact assets, gzip/406, ETags, keep-alive,
slow reader and CA). Authenticated checks still find the one issue and one
token. Receipts are `led-*` files under the migration backup directory below.

## Current deployment: N16R8 DevKitC-1 (2026-10-31)

Owner requested moving the API from the screen board to a new ESP32-S3
N16R8 DevKitC-1. Source USB identity was confirmed as `28:84:85:88:ce:28`,
16 MB flash / 8 MB embedded octal PSRAM, on COM20.

The complete 16,777,216-byte source flash is backed up at
`.local/backups/migration-20261031/ops-source-28848588ce28.bin` (gitignored,
contains credentials and application data). SHA-256:
`58100b84245148e637bf709ded467eab378c43bdda907417a2d2fb43815ff959`.
Esptool `verify_flash` against the source passed: `verify OK (digest matched)`.
The partition table matches `partitions.csv`; the `ota_0` image matches the
October 28 rename firmware SHA-256 recorded below. All NVS, OTA metadata,
issue storage and both application slots are included. Individual 1 MiB
chunks and a SHA-256 manifest are retained alongside the assembled image.
An earlier full read was interrupted by a cable swap; it produced no backup.

Migration completed to **ESP32-S3 N16R8 DevKitC-1**, MAC
`a4:cb:8f:d5:21:88`, at **192.168.1.165** (`https://ops-api.local`). The UART
socket is COM21 (CH343); the native USB console is now COM22. Both hardware
identification and the live API confirm 16 MB flash and 8 MB octal PSRAM.
Secure boot and flash encryption were disabled; no eFuses were changed.

The full source image was restored at offset zero at 460800 baud, retaining
NVS/tokens, issue storage, bootloader, both OTA slots and selection metadata.
The write hash passed, followed by a separate full 16 MB `verify_flash`
comparison (`verify OK (digest matched)`). No firmware rebuild was needed:
the unchanged October 28 build runs from `ota_0`, with `trial: false` and
OTA available. Existing admin credentials successfully listed the one token
and exported the one issue. Storage health is OK.

Strict household-CA/hostname TLS, live app/host/MAC, all seven exact bundled
assets, gzip/406, ETags, keep-alive, slow-reader checks and `/ca` passed.
Receipts, authenticated issue export and logs are in the backup directory.
Initial RSSI was -70 to -72 dBm, with zero disconnects. The initial clock/SNTP
warning cleared on its own; the final health check reports `ok` for every
check. Framework `UV_NO_BUILD=1 make check` and the deployment-file whitespace
check passed. No firmware source was changed during the migration.

The owner explicitly authorized discarding the new board's factory demo.
Its fast backup read failed with a corrupt packet; the slower partial backup
was stopped at the owner's direction. There is **no complete factory backup
of the new board**. The complete, verified old API backup above is retained.

`boards.py` and `TRACKER_MAC` now target the new board. Use `tracker-ota`
for routine updates; do not repeat first install or relayout. First-install
backup inputs no longer default to the old Waveshare demo. Keep the screen
board powered off until repurposed to avoid duplicate `ops-api.local` hosts.

## Previous deployment status (2026-10-28, screen board)

The temporary S3 has been renamed to `ops-api.local` with an app-only USB
update to the confirmed active `ota_0` slot; flash hash verification passed.
The API and Angular UI are both bundled. Live network verification is pending:
the board keeps timing out joining Wi-Fi at the computer, before its server
starts. This rename does not establish that the earlier transfer stalls are fixed.

`ops.local` now has S2 frontend firmware flashed; live verification is
pending connectivity (see `../ops_web/README.md`). The same Angular bundle selects `https://ops-api.local` when hosted
on `ops.local`, and uses relative API paths otherwise. The API permits CORS
from both HTTP and HTTPS `ops.local`, including PATCH and bearer-authenticated
uploads. API consumers must also update their configured tracker URL.

For routine updates, use Git Bash: run `make test-tracker` and the framework
`make check`, then `make tracker-ota`. Verify the returned version, completed
trial, health endpoint and UI. Keep the signing key and existing credentials.
USB relayout is already complete: do not repeat it or first install.

Current partitions are defined by `apps/issue_tracker/partitions.csv`:
two 3 MiB slots, otadata at 0x610000 and storage at 0x620000. The old layout
table below documents the first install only.

Physical power-cut drills are deferred by the owner's choice, not a blocker
for hobby deployment. Automated tests and the completed rollback drills are
the accepted evidence for now; power-loss behavior remains unverified.

The temporary home is the Waveshare ESP32-S3-Touch-LCD-2, MAC
`28:84:85:88:ce:28` (see `microcontroller/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md`).
The screen is not used. A P4 replaces it later: a new `boards.py` entry, layout and MAC.

## Commands (Git Bash, in `miniframework/`)

```sh
make test-tracker                     # desktop tests, clippy, fmt
make tracker-certs                    # certs/ops-api.crt from the existing household CA
make tracker-firmware                 # S3 image; Wi-Fi from mastomini_rs/.env, admin password from apps/issue_tracker/.env
make tracker-first-install PORT=COMn  # only over the backed-up factory demo
make tracker-ota                      # routine updates after network connectivity is verified
```

`tools/flash-s3.sh` checks the chip, requires the MAC, and reads the board's
partition table. It writes only if the table is this build's layout, or (first
install) exactly the table in the factory backup whose SHA-256 is recorded
in the Makefile. A first install also erases NVS and PHY data
(0x9000-0x10000) and nothing else.

For USB updates, inspect otadata first and use the boardsafe app-only writer
for the confirmed active slot. The legacy `tracker-flash` target writes the
first slot as well as boot metadata; a matching layout alone does not prove
that slot is active. Do not repeat first install or relayout on this board.

Undo, back to Waveshare's diagnostics app (16 MB, about 3.5 minutes):

```sh
python -m esptool --chip esp32s3 --port COMn -b 921600 write_flash 0 \
  ../factory-backups/esp32s3-touch-lcd-2-288488ce28.bin
```

## Layout

| Partition | Offset | Size | Holds |
|---|---|---|---|
| nvs | 0x9000 | 24 KiB | tokens (namespace `it`), Wi-Fi |
| phy_init | 0xf000 | 4 KiB | radio calibration |
| factory | 0x10000 | 3 MiB | the firmware (1.57 MB, 50%) |
| storage | 0x310000 | ~12.9 MiB | FAT on wear levelling, mounted at `/data`: `issues/journal.log`, `issues/snapshot.pb` |
| coredump | 0xFF0000 | 64 KiB | the last crash's backtrace |

The admin password is `TRACKER_ADMIN_PASSWORD` in `apps/issue_tracker/.env`
(gitignored). It's generated once and compiled in. Admin calls must use HTTPS.

## Log

### 2026-10-24: first install

- The owner authorized this board. Read-only enumeration showed only COM20,
  MAC `28:84:85:88:ce:28`. The factory backup's SHA-256 matched the record
  (`18ea2778…c24a`).
- `make tracker-first-install PORT=COM20`: the partition check said `factory`;
  only 0x9000-0x10000 was erased; bootloader, table and app were written and all
  three hashes verified.
- Boot: the firmware runs, but **Wi-Fi did not join**. The access point is
  found on channel 11 intermittently (reason 201, then 2 and 205): the board
  reaches `auth` and gets no answer. This matches the marginal signal at this
  desk recorded for the N16R8 (-77 to -81 dBm, 29 APs). The board keeps retrying
  on its own; storage is mounted after Wi-Fi joins. Next: move it nearer the
  access point, then probe `https://ops.local/.well-known/ops/health`.

### 2026-10-24: online

- The owner moved the board; it joined at 192.168.1.154 (-84 dBm, weak but
  steady, 0 disconnects). Verified HTTPS against the household CA for
  ops.local (Windows curl needs `--ssl-no-revoke`: the household CA has no
  revocation list). Health ok apart from `wifi.signal` warn: 185 KiB internal
  free, storage mounted (13,032 KiB free of 13,036 KiB), clock set.
- `/` answers `{"error":"not_found"}`: there is no web UI yet (tracker sprint 2).
  The steady blue light is power/backlight; the board has no status LED.
- Created token `sre-bot` (scope triage, prefix `it_8406`). The secret is in
  `apps/issue_tracker/.local/sre-bot-token.txt` (gitignored), for the SRE bot's
  "Tracker token" setting.
- Smoke test on the board: issue #1 filed (201), the repeat deduped (count 2),
  closed as wontfix with a comment. It stays as the install record.

### 2026-10-24: web UI built (pending flash)

- `make tracker-firmware` now builds the Angular UI into the image (1.66 MB).
  ops.local was not on USB, so it's not flashed yet. To flash it, plug the board in and run
  `make tracker-flash PORT=COMn` (same layout, so no factory step; the MAC is still checked).
  The issues and tokens on the FAT partition and in NVS are kept.
- Flashed with `make tracker-flash PORT=COM20`: MAC matched, partition check `same`,
  all three hashes verified. At the PC desk it does not join Wi-Fi (reason 201
  every ~20 s, retrying forever), as before; it serves once moved near the AP.

### 2026-10-24: OTA prepared (one USB re-layout pending)

- The new layout (`partitions.csv`) has two 3 MiB app slots, `otadata`, and
  storage moved to 0x620000 (9.8 MB). `partitions-v1.csv` is the old one.
  Rollback is enabled in the bootloader. The image is 1.85 MB (58% of a slot).
- Household update key: `miniframework/.local/ota/ota.seed` (secret) and
  `ota.pub`, compiled in. Never replace it: boards trust only it.
- Issues exported before the move: `apps/issue_tracker/.local/backups/ops-issues-2026-10-24.ndjson`
  (1 issue). Put it back with `POST /api/v1/import` (admin).
- Pending, with the board on USB: `make tracker-relayout PORT=COMn` (checks
  the MAC and exactly the v1 table; erases `otadata` and `storage`; keeps NVS
  with its tokens and Wi-Fi). Then re-import the backup, and from then on
  `make tracker-ota` over Wi-Fi.

### 2026-10-24: re-laid out, first OTA, drills passed

- `make tracker-relayout PORT=COM20`: the MAC matched; the partition check said
  `relayout` (the board held exactly `partitions-v1.csv`). Only `otadata`
  (0x610000) and `storage` (0x620000, 9.8 MB) were erased; bootloader (rollback
  on), table and app were written and the 3 hashes verified. NVS was kept: the
  `sre-bot` token still works.
- Downstairs: OTA reported `available`, running `ota_0`. The backup was
  re-imported (1 added).
- **First update over Wi-Fi** (`make tracker-ota`): 1,852,294-byte bundle,
  `ota_0` → `ota_1`, trial passed, kept (`0.1.0+a78192d+-20261025005039`).
- **Drills** (`make tracker-ota-drill`): `DRILL=panic` (crashes at boot) rolled
  back to `ota_1` by itself; `DRILL=unhealthy` (fails the 60 s gate) restarted
  at ~64 s and rolled back. The issues were intact after both.
  - Fixed on the way: mDNS dropped mid-push, so `ota-push.sh` now resolves once
    and pins the address (TLS still checks the name). And the board restarts
    faster than the poll interval, so a rollback is now "new version seen,
    then old", not "saw it offline".
- Not drilled (needs hands on the board): power pulled mid-upload and power
  pulled during the trial minute.

### 2026-10-27: intermittent UI-load investigation (no deployment)

- Board downstairs, owner reports roughly 10 feet from router. HTTPS verified
  using the existing household CA: `ops.local`, 192.168.1.154, MAC
  `28:84:85:88:ce:28`, build `a78192d+-20261025005039`, running `ota_1`.
  No firmware change, flash, or reset during this investigation.
- Root, main JS, stylesheet and three discovered lazy JS chunks all passed
  Content-Length, gzip decompression/CRC and framework ETag hash checks using
  partylocal's `tools/check-assets.mjs`. Downloaded main JS also passed
  `node --check`. Main JS is 74,960 compressed / 244,174 decoded bytes,
  compressed SHA-256
  `4956fe7d888293ce7a3591de98b3cf31ded46f0f749c9a9cb41242d297764c62`.
- Initial concurrency probes: one and three main-JS downloads all completed.
  Of six simultaneous downloads, five completed and one reset; the board's
  rejected counter increased from 0 to 1, with no TLS handshake failures or
  API errors. A subsequent JSON sys request succeeded.
- Instrumented follow-up reproduced ECONNRESET after TLS secureConnect and
  before response headers (0 response bytes). This distinguishes admission
  failure from a truncated response body. A concurrent JSON sys request also
  completed, though slowly. Heavier probes also stalled partway through JS
  responses and were aborted by client timeouts (20-second inactivity or
  18-second total deadline). Follow-up probes overlapped; their timings are
  not a controlled benchmark, and client-aborted partial bodies do not prove
  the server sends a short successful response.
- After stopping probes, sys and logs responded normally without reboot.
  Uptime 579 s, internal free 188,095 bytes / minimum 181,367, PSRAM free
  8,074,576 bytes, rejected 4, TLS failures 3 (after client aborts), API
  errors 0. RSSI -80 to -83 dBm, channel 11, Wi-Fi disconnects 0. Weak
  reported signal merits separate investigation but distance is not an
  established cause; memory exhaustion was not observed on this board.
- Code finding: the handshake task consults `TLS_ROOM` before accepting, but
  that flag reserves no slot during the handshake. The serving loop later
  dequeues the finished session unconditionally and `Mux::add` drops it if
  all slots are active. A full handoff queue also drops finished sessions.
  These are concrete failure paths consistent with observed admission resets;
  the precise path for each live reset was not captured. Tracker uses the
  small-board limit of three TLS clients despite having S3/8 MiB PSRAM.

Next implementation and validation plan:

1. Apply bounded backpressure across TLS handshake, completed-session handoff
   and serving admission. Keep completed sessions queued until the mux has
   room; retain ownership when the queue is full. Cover planned-restart drain
   too. Do not merely increase the connection limit or grow an unbounded queue.
2. Add deterministic Rust regressions for room disappearing during handshake,
   a full handoff, active response preservation, eventual admission and restart
   drain. Preserve existing partial-write / WouldBlock / TLS retry tests.
   Run framework checks and the dependent-app suites required by AGENTS.md.
3. Add a repeatable asset probe with explicit connect/header/body phases,
   byte counts, absolute deadlines, gzip/hash validation and concurrent small
   API requests. Run isolated rounds at 1, 3 and 6 connections, including
   keep-alive reuse. Separately test slow receiving to identify body stalls.
4. Add Angular/browser coverage for failed initial or lazy chunk loads with a
   visible recovery action, including preservation of any persisted draft.
   This is distinct from API submit-failure handling already tested in party.
5. Build a candidate firmware and obtain deployment authorization under
   AGENTS.md, then repeat the same live probes and compare rejected counts,
   complete bytes, latency and heap minima. Treat party's plain-HTTP issue as
   still open: this TLS-specific race alone cannot explain it.

### 2026-10-27: bounded TLS handoff fix deployed; body stalls remain

Owner authorized trying the fix. Built and signed with the existing OTA key,
then used the normal OTA endpoint (no erase or partition change). Running
`ota_0`, version `0.1.0+c0a598a+-20261028022021`, trial passed and kept at
22:31 local time. Firmware 1,852,480 bytes; signed bundle 1,852,774 bytes.
Firmware SHA-256: `6efbb50674da518adbf3f6f025a44764dfe8d831c622d97eebde067fc1e5310f`.

- Serving dequeues a finished TLS session only while the mux can admit it.
  A full handoff returns ownership to the producer, which keeps the completed
  session in its existing bounded pending slot. Completed handshakes are not
  repeated or expired as unfinished handshakes. Restart checks the queue too.
- No new payload buffer or higher connection limit: handoff remains 2 sessions,
  pending remains `limits.handshakes` (1 here), serving remains 3 TLS sessions.
  A pending timestamp becomes optional to mark completed sessions.
- Framework `make check` passes, plus ops-feature mux/handoff regressions.
  NanaCoin and Minicloud Rust + real-protocol smoke pass. Mastomini Rust,
  smoke and 27 client tests pass; conformance has 138 passes, 58 skips,
  13 expected failures and one account-lookup 422-vs-404 failure. Rebuilt
  unchanged HEAD sources in C:/tmp/ops-baseline and reproduced the same
  failure/counts, establishing it is unrelated to this patch.
- Board-safety tests run with a wheel-only pytest environment and PYTHONPATH,
  avoiding installation of esptool for host-only tests (the locked esptool
  release has no published wheel).
- Post-update read-only probe: `partylocal/tools/check-concurrent-assets.mjs`
  at 1, 3 and 6 simultaneous main-JS downloads, each plus a sys request,
  fresh connections and keep-alive reuse. 15/20 JS downloads completed with
  correct length/gzip/hash; 5 stalled partway through. All 6 JSON sys requests
  completed. No pre-header reset in these rounds, rejected=0, TLS failures=0.
  Thus the admission fix is deployed, but static-file reliability is NOT fixed.
- Heap under these rounds: internal minimum 179,607 bytes, largest block at
  least 106,496; PSRAM minimum 7,885,924. RSSI -77/-78, zero Wi-Fi disconnects.
  A separate 8-packet ping sample had no loss (6-108 ms); that short sample
  does not rule out radio/TCP delivery trouble during larger transfers.
- Remaining investigation: compare plain HTTP vs HTTPS body transfer, capture
  response-write stall events and TCP behavior, and isolate server progress
  from client timeouts. Do not call a successful small API probe a UI health check.

Additional evidence after the load probe: the board's retained incidents report
6 write-stall timeouts (15,000 ms), zero admission/handoff rejection and zero
allocation failures. Serving-loop gaps in the saved 390-545 s samples are at
most 2 ms; RSSI ranges -78 to -97 dBm. Thus at least some partial transfers
are terminated by the server's write-stall deadline, not just the diagnostic
client deadline. Plain HTTP fetched all 74,960 bytes in 8.34 s; a separate
verified HTTPS curl timed out at 60 s with 41,984 bytes. Signal quality remains
a lead even without association loss. Read-only evidence is saved under
`apps/issue_tracker/.local/diagnostics/20261027/` (gitignored).

### 2026-10-28: recurrent truncation, independent of Firefox

Read-only checks; no firmware deployment or restart this turn. Initial pinned
HTTP, HTTPS and ping probes timed out. Later the board answered without reboot:
uptime 35,679 s, same `c0a598a+-20261028022021` image, internal free 187,263 /
minimum 179,607, rejected 0, disconnects 0, RSSI -75. Gateway and party also
responded, establishing this was not a general loss of LAN access.

Verified HTTPS curl for `/main-YGDHC5I3.js` received HTTP 200 but only 6,144 of
74,960 bytes, then peer receive failure after 21.30 s (client deadline 30 s).
The same file over plain HTTP completed all 74,960 bytes in 15.48 s. Incidents
before the HTTPS test showed 8 request/write timeouts, zero admission rejection,
zero handoff-full; recent RSSI -79 to -75 and maximum serving-loop gap 2 ms.
Raw read-only evidence is in `.local/diagnostics/20261028/`.

Firefox's reported "classified as a bounce tracker" warning concerns navigation
heuristics and possible later cookie/site-data/cache purging. It cannot be the
sole cause of the incomplete transfer reproduced by curl. Tracker source has
same-origin Angular routing; no cross-site redirect chain was identified in
its bootstrap. No Firefox privacy settings were changed. Mozilla reference:
https://firefox-source-docs.mozilla.org/toolkit/components/antitracking/anti-tracking/bounce-tracking-protection/index.html

The remaining failure is response delivery/write stalls, not the already-fixed
TLS admission drop. Do not claim the site is healthy from JSON probes alone or
raise deadlines and label that a proven fix. Next diagnosis should capture TCP
retransmissions/acknowledgements alongside the server's write progress under
matched HTTP/HTTPS transfers. Wireshark tools were not found at their standard
Windows installation path on this computer.

USB follow-up: COM20 enumerates serial MAC `28:84:85:88:ce:28`. Passive
115200-baud capture with DTR/RTS disabled shows repeated `init -> auth -> init`,
`ESP_ERR_TIMEOUT`, and disconnect reasons 2 / 205. The board is unable to
join Wi-Fi in its current USB position, before the app's listener starts.
No flash, erase or deliberate reset was performed. Requested repositioning
while retaining USB so serial and network evidence can be correlated.
Windows pktmon is installed, but even its read-only status command returns
`Access is denied` for the driver; no capture/filter changes were attempted.

### 2026-10-28: ops-api.local rename deployed by USB

- Owner authorized the rename and deployment. Board identity remains `ops`,
  MAC `28:84:85:88:ce:28`, COM20; hostname and certificate are `ops-api.local`.
  The new certificate uses the existing household CA. Angular remains bundled.
- Read and saved otadata to `.local/backups/rename-20261028/otadata.bin`:
  valid sequence 3 selected `ota_0`; the other entry was valid sequence 2.
  Boardsafe checked image marker, chip, MAC and partition layout, then wrote
  only the app at 0x10000. Esptool reported `Hash of data verified`.
  NVS, issue storage, bootloader, partition table and otadata were preserved.
- Build `c0a598a+-20261028133805`, 1,852,816 bytes;
  SHA-256 `9b7a0687889c36e14fc146f5f0f3a30fd0a670ff8b0fa509a6420c2cf3216e7e`.
- `make test-tracker test-web`, full `UV_NO_BUILD=1 make check`, and
  `make tracker-firmware` passed. The final frontend suite has 23 passing tests.
  New tests exercise real Rust CORS preflight, auth errors, authenticated
  responses and hostile-origin rejection, plus Angular split-host API URLs,
  authenticated PATCH and binary uploads.
- Post-flash serial still shows Wi-Fi join timeouts (disconnect reason 2).
  Live mDNS, certificate, CORS and asset delivery checks remain pending until
  the board joins Wi-Fi. No S2 was flashed. Moving the frontend is a planned
  troubleshooting experiment, not a demonstrated repair of transfer stalls.
