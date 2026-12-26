# microcontroller

[Product page](https://matthewdeanmartin.github.io/microcontroller/)

Self-hosted web things on cheap ESP32 boards: small always-on servers for one
household. No soldering, no GPIO wiring.

This repo holds the shared framework, several apps, the board notes and the older
experiments. More apps live in their own repos and build against the framework here.

## Household apps

These 15 apps run on [`miniframework`](miniframework/) (Rust, with Angular where
there is a site). Eight are in this repo and seven are in four others.

They all have the same board commands (`make firmware`, `update`, `undo`, `probe`); see [the board guide](miniframework/docs/BOARDS.md). `make boards` in `miniframework/` lists which app runs on which board.

### In this repo

| App | What it does | Runs on | Address |
|---|---|---|---|
| [`housemetrics`](miniframework/apps/housemetrics/) | Collects and graphs readings from the other boards. The framework's reference app. | S2 Mini | `housemetrics.local` |
| [`issue_tracker`](miniframework/apps/issue_tracker/) | Issues for the house; the SRE bot files them. | S3 | `ops-api.local` |
| [`ops_web`](miniframework/apps/ops_web/) | Serves the issue tracker's site. | S2 Mini | `ops.local` |
| [`gamematcher`](apps/gamematcher/) | Plans game nights: post a plan, tick games and times. | Waveshare C6 LCD | `gamematcher.local` |
| [`homemail`](apps/homemail/) | Household mail over SMTP and IMAP, with a small webmail. | S3 | `homemail.local` |
| [`neonleaf`](apps/neonleaf/) | A pocket e-reader. Wi-Fi is optional. | Waveshare S3 Touch LCD 2 | `neonleaf.local` |
| [`tsukumogami`](apps/tsukumogami/) | Tsuku, an agent that keeps a journal and runs tools. | P4 | `tsuku.local` |
| [`kotodama`](apps/kotodama/) | Speaks announcements for the boards. | Windows PC | `kotodama.local` |

### In their own repos

| App | What it does | Runs on | Address |
|---|---|---|---|
| [`nanacoin`](https://github.com/matthewdeanmartin/nanacoin) | Household currency, ledger and marketplace. | S3 | `nanacoin.local` |
| [`mastomini`](https://github.com/matthewdeanmartin/mastomini) · `mastomini_rs` | The household Mastodon server. | P4 | `mastomini.local` |
| [`mastomini`](https://github.com/matthewdeanmartin/mastomini) · `mastomini_bots` | Mastodon bots, including the SRE bot that watches the boards. | S3 | `mastomini-bots.local` |
| [`mastomini`](https://github.com/matthewdeanmartin/mastomini) · `minicloud_rs` | File storage, a small MQTT broker and a kitchen screen. | C6 (none today: its board now runs `gamematcher`) | |
| [`merit_ledger`](https://github.com/matthewdeanmartin/merit_ledger) · `meritledger_rs` | Buddhist practice ledger with a touch screen. | Waveshare S3 Touch LCD 1.47 | `meritledger.local` |
| [`partylocal`](https://github.com/matthewdeanmartin/partylocal) | Clubs, parties and RSVPs. | S3 | `party.local` |
| [`remotestorage`](https://github.com/matthewdeanmartin/remotestorage) | Per-person storage for other apps (remoteStorage protocol). | S3 | `remotestorage.local` |

These repos find the framework by relative path, so clone them side by side:

```text
github/
  microcontroller/     this repo: miniframework, shoji-ui, shoji-model
  mastomini/
  merit_ledger/
  nanacoin/
  partylocal/
  remotestorage/
```

A change to the framework changes all of them. Before committing one, run each app's
tests; [`miniframework/AGENTS.md`](miniframework/AGENTS.md) has the rules.

## Shared pieces and companions

| Project | What it is |
|---|---|
| [`miniframework`](miniframework/) | HTTP, HTTPS and HTTP/2 server, Wi-Fi, storage, sessions, health checks, signed updates and board tools. |
| [`thumbos`](thumbos/) | Fusuma, the Windows desktop client for the boards, and firmware for the Chonkster file server (`chonkster.local`). |
| [`thumbos/shoji-ui`](thumbos/shoji-ui/) | Lets a board describe its own desktop screens. Most of the apps above use it. |
| [`kikimimi`](apps/kikimimi/) | Wake word and voice commands for Tsuku, with a Windows panel. |
| [`p4-ear`](demos/p4-ear/) | One-shot microphone test for the P4 board. |
| [`homelab`](apps/homelab/) | Angular directory of everything on the home network. |
| [`traefik`](apps/traefik/) | Lets several apps on one Windows PC share port 443 on the home network. |
| [`mailbox`](apps/mailbox/) | Cloudflare Worker that holds messages from the internet until a board collects them. No app uses it yet. |

## Earlier experiments

| Project | What it is |
|---|---|
| [`async_worker_rs`](demos/async_worker_rs/) | Rust on the S2 Mini: HTTP 202 job tokens, polling and a bounded background worker. |
| [`hello_wifi`](demos/hello_wifi/) | C and ESP-IDF. A status page over Wi-Fi. |
| [`hello_wifi_py`](demos/hello_wifi_py/) | MicroPython. The same page, with a local preview and a 3-second deploy. |
| [`hello_wifi_s3_py`](demos/hello_wifi_s3_py/) | MicroPython on the S3. A live system dashboard and an RGB status light. |
| [`secret_messages`](apps/secret_messages/) | MicroPython. A household pastebin that encrypts each message for its readers. |
| [`screen_info`](demos/screen_info/) | C and ESP-IDF on the Waveshare C6 LCD. A live screen and LAN dashboard. |
| [`archive`](archive/) | Retired NanaCoin code, including the TinyGo version, kept for reference. |

## Boards

| Board | Chip | Notable |
|---|---|---|
| [DiGiYes ESP32-S2 Mini](boards/BOARD_SKILL_ESP32_S2_MINI.md) | ESP32-S2 | 4 MB flash, 2 MB PSRAM, native USB only |
| [ESP32-S3-N16R8](boards/BOARD_SKILL_ESP32_S3_N16R8.md) | ESP32-S3 | 16 MB flash, 8 MB PSRAM, dual-core, BLE |
| [Waveshare S3 Touch LCD 2](boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md) | ESP32-S3 | 240×320 touch screen |
| [Waveshare S3 Touch LCD 1.47](boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_1_47.md) | ESP32-S3 | Small touch screen, no RGB LED |
| [Waveshare C6 LCD 1.47](boards/BOARD_SKILL_ESP32_C6_LCD_1_47.md) | ESP32-C6 | 4 or 8 MB flash, no PSRAM, 172×320 screen, Wi-Fi 6 |
| [Waveshare ESP32-P4-WIFI6](boards/BOARD_SKILL_ESP32_P4_WIFI6.md) | ESP32-P4 | The fastest and roomiest: 32 MB flash, 32 MB PSRAM |

These pages are for anyone with the same board. [My boards](boards/my-boards.md) lists which of mine runs what.

## Docs

Full write-up in [`docs/`](docs/) — build with `cd docs && make serve`.

- **Basic Setup** — ESP-IDF from unboxing to serving a page, including the
  failures along the way
- **MicroPython** — the Python workflow, `esp32.local`, signal and placement,
  the REPL
- **Secret Messages** — the encryption scheme and why it is not public-key
  crypto, the board diagnostics tab, and using Mastodon as a doorbell

## Quick start

```powershell
cd demos/hello_wifi_py
python dev_server.py          # preview at localhost:8000, no board needed
.\deploy.ps1 -Port COM6       # push to the board, ~3 seconds
```

Then <http://esp32.local>.

## Constraints worth remembering

The MicroPython examples have these practical constraints:

- **~1MB RAM** for your code after the interpreter
- **One request at a time** — fine for a household, wrong for real traffic
- **No practical HTTPS** — TLS is painful at this size
- **Slow** — roughly 10–100× slower than C, which rarely matters for I/O

Anything needing real traffic, large data, or secrets over the internet belongs
on a real machine.
