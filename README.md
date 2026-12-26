# microcontroller

Self-hosted web apps for a household, running on ESP32 boards that cost around $10. Each app is one
small, always-on server: mail, game nights, an issue tracker, metrics. There is no soldering and no cloud account.

The repo holds [miniframework](miniframework/), the Rust and Angular framework the apps are built on,
[thumbOS](thumbos/), a Windows desktop that opens the boards' screens as windows, and the apps themselves.

[Website](https://matthewdeanmartin.github.io/microcontroller/) ·
[Try Party](https://matthewdeanmartin.github.io/partylocal/) and
[NanaCoin](https://matthewdeanmartin.github.io/nanacoin/) in your browser

## Install

You don't need a board to look around. With Rust, Node.js 24, `make` and Bash (Git Bash on Windows):

```sh
git clone https://github.com/matthewdeanmartin/microcontroller
cd microcontroller/miniframework/web && npm ci
cd .. && make run-bundle        # a metrics dashboard on http://127.0.0.1:8080, password "admin"
```

[Install an app](miniframework/docs/INSTALL.md) covers certificates, Wi-Fi and putting an app on a board.

## Household apps

These run on miniframework.

| App | What it does | Runs on | Address |
|---|---|---|---|
| [`housemetrics`](miniframework/apps/housemetrics/) | Collects and graphs readings from other boards. The framework's reference app | S2 Mini | `housemetrics.local` |
| [`issue_tracker`](miniframework/apps/issue_tracker/) | Issues for the house, filed by people and by boards | S3 | `ops-api.local` |
| [`ops_web`](miniframework/apps/ops_web/) | Serves the issue tracker's site from a second board | S2 Mini | `ops.local` |
| [`gamematcher`](apps/gamematcher/) | Plans game nights | Waveshare C6 LCD | `gamematcher.local` |
| [`homemail`](apps/homemail/) | Household mail over SMTP, IMAP and a small webmail | S3 | `homemail.local` |
| [`neonleaf`](apps/neonleaf/) | A pocket e-reader | Waveshare S3 Touch LCD 2 | `neonleaf.local` |
| [`tsukumogami`](apps/tsukumogami/) | Tsuku, an agent that keeps a journal and runs tools | P4 | `tsuku.local` |
| [`kotodama`](apps/kotodama/) | Speaks announcements for the boards | Windows PC | `kotodama.local` |

More apps live in their own repos and build against the framework here:

| App | What it does | Runs on | Address |
|---|---|---|---|
| [`nanacoin`](https://github.com/matthewdeanmartin/nanacoin) | Household currency, ledger and marketplace | S3 | `nanacoin.local` |
| [`mastomini`](https://github.com/matthewdeanmartin/mastomini) | A Mastodon server for one household, its bots, and `minicloud` file storage | P4, S3, C6 | `mastomini.local` |
| [`merit_ledger`](https://github.com/matthewdeanmartin/merit_ledger) | Buddhist practice ledger with a touch screen | Waveshare S3 Touch LCD 1.47 | `meritledger.local` |
| [`partylocal`](https://github.com/matthewdeanmartin/partylocal) | Clubs, parties and RSVPs | S3 | `party.local` |
| [`remotestorage`](https://github.com/matthewdeanmartin/remotestorage) | Per-person storage for other apps | S3 | `remotestorage.local` |

They find the framework by relative path, so clone them beside `microcontroller`.

## Other apps

| App | What it does |
|---|---|
| [`kikimimi`](apps/kikimimi/) | Wake word and voice commands for Tsuku, with a Windows panel |
| [`homelab`](apps/homelab/) | Finds and lists everything on the home network |
| [`mailbox`](apps/mailbox/) | Lets people on the internet leave messages for a board that is never online itself |
| [`secret_messages`](apps/secret_messages/) | An encrypted household pastebin, in MicroPython |
| [`traefik`](apps/traefik/) | Lets several apps on one Windows PC share port 443 |

## Demos

Small and separate. A good place to start with one board.

| Demo | What it shows |
|---|---|
| [`hello_wifi`](demos/hello_wifi/) | C and ESP-IDF: a status page over Wi-Fi |
| [`hello_wifi_py`](demos/hello_wifi_py/) | The same page in MicroPython, with a PC preview and a 3-second deploy |
| [`hello_wifi_s3_py`](demos/hello_wifi_s3_py/) | A live system dashboard and an RGB status light |
| [`async_worker_rs`](demos/async_worker_rs/) | Slow work behind HTTP 202 and polling, in Rust |
| [`screen_info`](demos/screen_info/) | A live display on a board with a built-in screen |
| [`p4-ear`](demos/p4-ear/) | A microphone test for the P4 |

## Boards

| Board | Chip | Notable |
|---|---|---|
| [DiGiYes ESP32-S2 Mini](boards/BOARD_SKILL_ESP32_S2_MINI.md) | ESP32-S2 | 4 MB flash, 2 MB PSRAM, native USB only |
| [ESP32-S3-N16R8](boards/BOARD_SKILL_ESP32_S3_N16R8.md) | ESP32-S3 | 16 MB flash, 8 MB PSRAM, dual-core, BLE |
| [Waveshare S3 Touch LCD 2](boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md) | ESP32-S3 | 240×320 touch screen |
| [Waveshare S3 Touch LCD 1.47](boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_1_47.md) | ESP32-S3 | 172×320 touch screen |
| [Waveshare C6 LCD 1.47](boards/BOARD_SKILL_ESP32_C6_LCD_1_47.md) | ESP32-C6 | 172×320 screen, Wi-Fi 6, no PSRAM |
| [Waveshare ESP32-P4-WIFI6](boards/BOARD_SKILL_ESP32_P4_WIFI6.md) | ESP32-P4 | 32 MB flash, 32 MB PSRAM |

These pages are for anyone with the same board. [My boards](boards/my-boards.md) lists which of mine runs what.

## Guides

[`docs/`](docs/index.md) teaches the basics on Windows: ESP-IDF from unboxing to a web page, the MicroPython
workflow, Wi-Fi signal, and how secret_messages encrypts. Preview it with `cd docs && make serve`.

## Prior art

- **[ESPHome](https://esphome.io/) and [Tasmota](https://tasmota.github.io/docs/)** are the better choice for sensors,
  switches and lights. These apps have no sensors. They are ordinary web apps that happen to run on a board.
- **A Raspberry Pi or an old PC** runs standard server software and holds far more data. A board uses less power and
  has less to maintain, and one failure takes down one app.

## Limits

- **For a home network only.** Nothing here is hardened for the internet.
- Expect tens of users and thousands of records. Most apps have no automatic backup.
- Firmware builds are only tested on Windows.
- [`archive/`](archive/) holds retired code, and [`spec/`](spec/) holds plans.

[MIT licence](LICENSE)
