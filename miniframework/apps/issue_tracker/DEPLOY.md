# Deploy the issue tracker to ops.local

The temporary home is the Waveshare ESP32-S3-Touch-LCD-2, MAC
`28:84:85:88:ce:28` (see `microcontroller/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md`).
The screen is not used. A P4 replaces it later: a new `boards.py` entry, layout and MAC.

## Commands (Git Bash, in `miniframework/`)

```sh
make test-tracker                     # desktop tests, clippy, fmt
make tracker-certs                    # certs/ops.crt from the household CA (once; never replaced)
make tracker-firmware                 # S3 image; Wi-Fi from mastomini_rs/.env, admin password from apps/issue_tracker/.env
make tracker-first-install PORT=COMn  # only over the backed-up factory demo
make tracker-flash PORT=COMn          # later updates: same layout only
```

`tools/flash-s3.sh` checks the chip, requires the MAC, and reads the board's
partition table. It writes only if the table is this build's layout, or (first
install) exactly the table in the factory backup whose SHA-256 is recorded
in the Makefile. A first install also erases NVS and PHY data
(0x9000-0x10000) and nothing else.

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
