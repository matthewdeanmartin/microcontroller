# Deploy housemetrics to the ESP32-S2 Mini

How to build, flash and check housemetrics on an ESP32-S2 Mini. Read **Rules** before touching a board.
For routine updates, `make update` in [the board guide](../../docs/BOARDS.md) is the shorter way.

| | housemetrics board |
|---|---|
| Address | `https://housemetrics.local`, `http://housemetrics.local` |
| Board | DiGiYes ESP32-S2 Mini (ESP32-S2FNR2 rev 1.0): one core, 4 MiB flash, 2 MiB PSRAM |
| MAC | `80:65:99:f0:1c:9c` (this household's; yours goes in `boards.py`) |
| USB | native USB, used only by the chip's ROM loader (download mode: `VID_303A&PID_0002`, seen on COM4 and COM18) |
| Flash layout | NVS 24 KiB at `0x9000`, phy 4 KiB, factory app 3.88 MiB at `0x10000`, core dump 64 KiB at `0x3F0000` (`partitions.csv`) |
| Console | UART0 (GPIO 43/44). The app does not use USB: Windows sees nothing while it runs. The log is served at `/api/v1/log.txt` |
| Build profile | `sdkconfig.defaults`, `Profile::s2()`, `Limits::small_board()` |
| Cargo target dir | `C:/tmp/mfw-s2` |
| Certificate | `certs/housemetrics.crt` for `housemetrics.local`, `localhost`, `127.0.0.1`; signed by the household CA |
| Data | metrics in RAM only (gone on every reset); device tokens and scrape targets in NVS namespace `hm` |

`tools/flash.sh` prints the MAC before writing. It refuses a board whose partition table has NanaCoin's `ledger`
partition unless given `--replace-nanacoin`.

## Rules for humans and automation

1. **Identify before writing.** Read the MAC; it must match
   `boards.py`.
   Do not infer which board is attached from files in a repo.
2. **No erase.** Flashing writes bootloader, partition table and app only.
   NVS (device tokens, scrape targets) survives. Never `erase_flash`
   without the owner's say-so.
3. **No new CA.** Certificates come from mastomini's CA via `make certs`.
   Reissue the leaf (same CA) for a new IP; never rotate the CA to fix a
   deployment.
4. **A flash resets the metrics.** They live in RAM. Say so before flashing
   a board someone is using.
5. **Agents ask before flashing or resetting.** The owner has to press the
   buttons anyway.

## Prerequisites

- Git Bash, the Windows ESP-IDF install (`C:\Espressif`, IDF v5.5.3), the
  `esp` Rust toolchain, Node 24, uv. `tools/build-firmware.sh` sets every
  ESP-IDF variable itself; no PowerShell or `idf.py` needed.
- `apps/housemetrics/.env` (gitignored) with `HOUSEMETRICS_ADMIN_PASSWORD`,
  and Wi-Fi either there (`HOUSEMETRICS_WIFI_SSID` / `_PASSWORD`) or in the
  file named by `MINIFRAMEWORK_ENV`. This household uses mastomini's:
  `MINIFRAMEWORK_ENV=C:/github/mastomini/mastomini_rs/.env`.

## 1. Check the tree

```sh
cd miniframework
make check        # Rust tests, clippy, fmt, TypeScript decoder tests, Angular build
```

## 2. Build

Scrape destinations come from this app's `config/scrapes.json`. The build
validates and embeds it; boot reconciles its managed targets into NVS while
preserving unrelated manual targets and device tokens. To select a different
file, set `HOUSEMETRICS_CONFIG` to its absolute path. Keep credentials in the
existing private settings, never in this non-secret file. The four default
targets use HTTP `/metrics` and need no admin credentials or TLS handshakes.
Changes to the file require an app rebuild.

```sh
MINIFRAMEWORK_ENV=C:/github/mastomini/mastomini_rs/.env make firmware
```

Builds the Angular app, bundles it (gzip only), and the firmware. Output:
`C:/tmp/mfw-s2/xtensa-esp32s2-espidf/release/housemetrics-esp32.bin` plus
`bootloader.bin` and `partition-table.bin`. The script refuses an image
larger than the app partition. A first build (or an `sdkconfig.defaults`
change) rebuilds ESP-IDF: several minutes. No board is touched.

## 3. Download mode

Build once and use those images for Step 4; `make flash` does not rebuild.
If source, config or certificate inputs change, rebuild before flashing.
Mastomini's two-socket S3 advice does not replace this S2's manual BOOT/RST
procedure.

The S2 Mini has no auto-reset circuit and esptool cannot reset it into the
loader. By hand: **hold BOOT (`0`), tap RST, release BOOT.** Then find the
port:

```sh
powershell -NoProfile -Command "Get-CimInstance Win32_PnPEntity | Where-Object { \$_.Name -match 'COM\d' } | Select Name, DeviceID"
```

Look for `VID_303A&PID_0002`. Because the running app shows the same ID,
the only proof the board is in download mode is that esptool connects.
"No serial data received" on a `PID_0002` port means it is the running app:
press the buttons again.

## 4. Flash

```sh
make flash PORT=COMn
```

The script: reads the MAC (prints it: check it against `boards.py`), waits for the
port to come back (the loader drops off USB after every esptool step), reads
the partition table (refuses a NanaCoin bank), then writes bootloader
(`0x1000`), partition table (`0x8000`) and app (`0x10000`) and verifies each
hash. Three `Hash of data verified.` lines mean the image is on the board.
A pySerial "device attached to the system is not functioning" error **after**
those lines is esptool losing the port as the chip leaves USB; it is
harmless.

Then **tap RST** to start the app (it stays in the loader otherwise).

## 5. Watch it come up

The blue LED (GPIO 15) is the boot log you can see from across the room:

| What you see | Meaning |
|---|---|
| 1.5 s on, then 1–6 quick flashes | POST: firmware started. Flashes = why it reset: 1 power on, 2 reset button/software/USB, 3 crash, 4 watchdog, 5 brownout, 6 other |
| N blinks, 1.6 s dark, repeating | Startup failed at step N: 1 system, 2 NVS, 3 Wi-Fi driver, 4 Wi-Fi join, 5 time/mDNS, 6 app setup, 7 listeners |
| Slow blink, 1 s on / 1 s off | Not on Wi-Fi yet (joining retries forever) |
| Solid on | On Wi-Fi, server not listening yet |
| `housemetrics` in Morse, three slow blinks, 3 s dark | Healthy and serving (one cycle ≈ 30 s) |
| Mostly on, short dark beat | Degraded: no mDNS, or a TLS/connection failure in the last 10 s |
| Fast blink, 5 per second | Stalled: the serving loop or TLS task stopped turning |

A normal boot: POST, slow blink for a few seconds, Morse within ~10 s.
`/api/v1/sys` reports the same state as `status`, and `reset_reason`.

**The board's log is served by the board** (no USB needed). After a C-level
crash it starts with `crash report:` and `crash backtrace:` lines from the
core dump; map the addresses with
`bash tools/addr2line.sh housemetrics-esp32 0x40... 0x40...` (same build only).


```sh
curl http://housemetrics.local/api/v1/log.txt          # this boot, plus the previous boot's last lines after a crash
curl "http://housemetrics.local/api/v1/log?after=120"   # only lines after #120 (any wire format)
```

and the **Board log** card on the System page. It holds every Rust log line
and ESP-IDF's own C log lines (Wi-Fi, esp-tls, mbedTLS) in a 16 KiB ring,
plus a health line every 60 s (memory and low-water marks, free stack per
task, TLS ok/failed, open connections). The newest ~2 KiB is mirrored in RTC
memory, so after a crash, watchdog or software reset the next boot shows
`previous boot ended: <reason>` and that boot's last lines, including a Rust
panic's message. Not captured: the ESP-IDF panic handler's register dump
(it prints through the ROM).

Serial console (fallback): a `PID_0002` port while the app runs; read with
pySerial at 115200 with DTR/RTS low. It does not always enumerate.

## 6. Prove it is serving

```sh
curl -s http://housemetrics.local/api/v1/sys | python -m json.tool | head -20
curl -s --cacert apps/housemetrics/certs/household-ca.crt https://housemetrics.local/api/v1/sys >/dev/null && echo https ok
```

Check: `reset_reason` (`power on` / `reset pin` after a flash; **`crash`
means it fell over**), `status` `healthy`, `heap.psram_min` above ~200 KiB,
`build` matches `git rev-parse --short HEAD` (`+` = uncommitted changes).

Windows resolves `.local` slowly (seconds); use the IP for measurements.
HTTPS by IP needs the IP in the certificate:

```sh
mv apps/housemetrics/certs/housemetrics.{crt,key} ../.local/   # keep the old pair
MINIFRAMEWORK_CERT_IPS=<board-ip> make certs firmware        # same CA, nothing to re-trust
```

## 7. Measure

```sh
make bench URL=https://housemetrics.local     # fresh / resumed / warm TLS x payloads x formats
cd bench && uv run writer --url http://<board-ip> --token hm_... --backfill 6h --live
```

and the **Format lab** page. Crash check after any load test: `uptime_ms`
did not reset and `reset_reason` is unchanged.

## Stop conditions

| Symptom | Meaning / action |
|---|---|
| Flash script prints a MAC that isn't in `boards.py` | Wrong board. Stop |
| "This board holds a NanaCoin bank" | It is NanaCoin's S2. Stop unless the owner decided to end that bank |
| "No ESP32-S2 answered" | Not in download mode (or it is the running app on a `PID_0002` port). BOOT+RST again |
| Fewer than three "Hash of data verified" | Write incomplete. Re-enter download mode and flash again |
| LED blinks a number | Startup failed at that step (table above); `startup failed at step N: …` repeats in the log every 5 s |
| `reset_reason: crash` after use | Something crashed it. Note what was running; check [the log](spec/deploy-log.md) for known causes |
| Slow blink forever | Wi-Fi credentials or signal. |

## Memory budget (`Profile::s2()`)

| What | Size |
|---|---|
| Raw metric blocks | 1536 × 256 B = 384 KiB (+ 36 KiB metadata) |
| Rollups | 48 series × 288 × 20 B = 270 KiB (3 days at 15 min) |
| Connections | 3 TLS + 3 HTTP; 12 KiB request buffer each; TLS ~25 KiB per session |
| Response scratch | 96 KiB, plus up to 192 KiB of unsent responses |
| gzip (when asked) | ~230 KiB heap + a 96 KiB helper stack, while compressing |

Measured idle after boot: PSRAM 1.26 MB free of 2.09 MB,
internal RAM 51 KB free (31 KB largest block).
