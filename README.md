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
| [`gamematcher`](gamematcher/) | Plans game nights: post a plan, tick games and times. | Waveshare C6 LCD | `gamematcher.local` |
| [`homemail`](homemail/) | Household mail over SMTP and IMAP, with a small webmail. | S3 | `homemail.local` |
| [`neonleaf`](neonleaf/) | A pocket e-reader. Wi-Fi is optional. | Waveshare S3 Touch LCD 2 | `neonleaf.local` |
| [`tsukumogami`](tsukumogami/) | Tsuku, an agent that keeps a journal and runs tools. | P4 | `tsuku.local` |
| [`kotodama`](kotodama/) | Speaks announcements for the boards. | Windows PC | `kotodama.local` |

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
| [`kikimimi`](kikimimi/) | Wake word and voice commands for Tsuku, with a Windows panel. |
| [`p4-ear`](p4-ear/) | One-shot microphone test for the P4 board. |
| [`homelab`](homelab/) | Angular directory of everything on the home network. |
| [`mailbox`](mailbox/) | Cloudflare Worker that holds messages from the internet until a board collects them. No app uses it yet. |

## Earlier experiments

| Project | What it is |
|---|---|
| [`nanacoin`](nanacoin/) | The original TinyGo NanaCoin. Frozen; the Rust version above replaced it. |
| [`async_worker_rs`](async_worker_rs/) | Rust on the S2 Mini: HTTP 202 job tokens, polling and a bounded background worker. |
| [`hello_wifi`](hello_wifi/) | C and ESP-IDF. A status page over Wi-Fi. |
| [`hello_wifi_py`](hello_wifi_py/) | MicroPython. The same page, with a local preview and a 3-second deploy. |
| [`hello_wifi_s3_py`](hello_wifi_s3_py/) | MicroPython on the S3. A live system dashboard and an RGB status light. |
| [`secret_messages`](secret_messages/) | MicroPython. A household pastebin that encrypts each message for its readers. |
| [`screen_info`](screen_info/) | C and ESP-IDF on the Waveshare C6 LCD. A live screen and LAN dashboard. |
| [`archive`](archive/) | Retired NanaCoin code, kept for reference. |

## Boards

| Board | Chip | Notable |
|---|---|---|
| [DiGiYes ESP32-S2 Mini](BOARD_SKILL_ESP32_S2_MINI.md) | ESP32-S2 | 4 MB flash, 2 MB PSRAM, native USB only |
| [ESP32-S3-N16R8](BOARD_SKILL_ESP32_S3_N16R8.md) | ESP32-S3 | 16 MB flash, 8 MB PSRAM, dual-core, BLE |
| [Waveshare S3 Touch LCD 2](BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md) | ESP32-S3 | 240×320 touch screen |
| [Waveshare S3 Touch LCD 1.47](BOARD_SKILL_ESP32_S3_TOUCH_LCD_1_47.md) | ESP32-S3 | Small touch screen, no RGB LED |
| [Waveshare C6 LCD 1.47](BOARD_SKILL_ESP32_C6_LCD_1_47.md) | ESP32-C6 | 8 MB flash, no PSRAM, 172×320 screen, Wi-Fi 6 |
| Waveshare ESP32-P4-WIFI6 | ESP32-P4 | The fastest and roomiest. No board page here yet. |

Which physical board runs which app, with hardware addresses:
[first group](thumbos/docs/household-boards.md), [second group](thumbos/docs/household-boards-2.md).

## Docs

Full write-up in [`docs/`](docs/) — build with `cd docs && make serve`.

- **Basic Setup** — ESP-IDF from unboxing to serving a page, including the
  failures along the way
- **MicroPython** — the Python workflow, `esp32.local`, signal and placement,
  the REPL
- **Secret Messages** — the encryption scheme and why it is not public-key
  crypto, the board diagnostics tab, and using Mastodon as a doorbell
- **[TinyGo and NanaCoin](docs/tinygo/index.md)** — firmware development for
  application programmers, the web framework, household domain, memory,
  storage, concurrency and load testing

## Quick start

```powershell
cd hello_wifi_py
python dev_server.py          # preview at localhost:8000, no board needed
.\deploy.ps1 -Port COM6       # push to the board, ~3 seconds
```

Then <http://esp32.local>.

## Roadmap

Ideas for useful home-server applications, roughly easiest first. All are
web-only — no sensors, no soldering.

### Family message board — ~~done~~, see [`secret_messages`](secret_messages/)

Built, with per-recipient encryption on top. The one part not done is
persistence: it holds 50 messages in RAM and a reboot clears them. Writing to
flash is the obvious next step, and the reason to want it.

### Household dashboard

One page pulling together a few things worth glancing at — weather, transit
times, whatever APIs are handy. The board fetches on a timer and caches.

Teaches outbound HTTP and JSON parsing, which opens up every public API.

### Chore / rota tracker

Checkboxes that reset weekly. A small state machine, and a natural step up from
a static status page.

### Countdown / status sign

"Days until X", "bins go out tomorrow", a clock. Low effort, and nicer as a
dedicated always-on page than as a phone app.

### Uptime monitor

The board pings your other services and shows what is up. A pleasing inversion —
the tiny thing watching the big things — and a natural extension of
`hello_wifi_py/watch.ps1`.

### LAN pastebin — ~~done~~, folded into [`secret_messages`](secret_messages/)

Paste on one device, read it on another. It ended up with accounts after all,
because "only these people can read it" turned out to be the interesting part.

## Constraints worth remembering

The original MicroPython examples have these practical constraints (the
TinyGo application's budgets and concurrency are documented separately):

- **~1MB RAM** for your code after the interpreter
- **One request at a time** — fine for a household, wrong for real traffic
- **No practical HTTPS** — TLS is painful at this size
- **Slow** — roughly 10–100× slower than C, which rarely matters for I/O

Anything needing real traffic, large data, or secrets over the internet belongs
on a real machine.
