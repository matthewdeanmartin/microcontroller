# My boards

The boards in this house: which is which, what each one runs, and where its backup is. If you just own one
of these models, read its page instead:
[S2 Mini](BOARD_SKILL_ESP32_S2_MINI.md) · [S3 N16R8](BOARD_SKILL_ESP32_S3_N16R8.md) ·
[C6 LCD 1.47](BOARD_SKILL_ESP32_C6_LCD_1_47.md) · [S3 Touch LCD 1.47](BOARD_SKILL_ESP32_S3_TOUCH_LCD_1_47.md) ·
[S3 Touch LCD 2](BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md) · [P4 WIFI6](BOARD_SKILL_ESP32_P4_WIFI6.md)

**Identify a board by its MAC, never by its port or its look.** Ports change, and several boards share the USB
ID `303A:1001`. Each app's `boards.py` holds the MAC that its updates insist on. If this page disagrees with
that file, the file is right. `make boards` in `miniframework/` lists every app's board and its address.

## In use

| MAC | Model | Runs | Last seen on |
|---|---|---|---|
| `80:65:99:f0:1c:9c` | S2 Mini | housemetrics, `housemetrics.local` | COM4 |
| `80:65:99:f0:7b:68` | S2 Mini | ops_web, `ops.local` | COM4 |
| `ac:a7:04:2c:2c:04` | S3 N16R8 | nanacoin, `nanacoin.local` | COM13 |
| `ac:a7:04:2c:38:b8` | S3 N16R8 | mastomini_bots, `mastomini-bots.local` | COM5 |
| `ac:a7:04:2c:29:9c` | S3 N16R8 | partylocal, `party.local` | COM11 |
| `a4:cb:8f:d3:4e:a4` | S3 N16R8 | homemail, `homemail.local` | COM24 |
| `a4:cb:8f:d3:60:38` | S3 N16R8 | remotestorage, `remotestorage.local` | |
| `a4:cb:8f:d5:21:88` | S3 N16R8 | issue_tracker, `ops-api.local` | COM14 |
| `28:84:85:88:ce:28` | S3 Touch LCD 2 | neonleaf, `neonleaf.local` | COM16 |
| `28:84:85:b1:70:e4` | S3 Touch LCD 1.47 | merit_ledger, `meritledger.local` | COM12 |
| `ac:eb:e6:1e:13:40` | C6 LCD 1.47 | gamematcher, `gamematcher.local` | COM17 |
| `e8:f6:0a:e3:6f:a2` | P4 WIFI6 | mastomini, `mastomini.local` | COM19 |
| `e8:f6:0a:e8:1d:6e` | P4 WIFI6 | tsukumogami, `tsuku.local` | COM15 |
| `80:f1:b2:d7:26:0e` | P4 WIFI6 | thumbOS "Chonkster", `chonkster.local` | COM4 |

COM3 on the build PC is the motherboard's Intel AMT port, not a board.

## Not in use

| MAC | Model | State |
|---|---|---|
| `80:f1:b2:d7:33:91` | P4 WIFI6 | Factory firmware. Used for microphone tests ([`p4-ear`](../demos/p4-ear/README.md)) on COM18 |
| `a0:f2:62:e3:a5:c4` | Unidentified S3 with a small screen | Factory firmware. See [below](#the-unidentified-screen) |

`secret_messages` (`secrets.local`) may still be running on a board too. Which one isn't recorded.

## Notes by board

### S2 Minis

- `80:65:99:f0:1c:9c` was the first board here: it is the one in the [setup guide](../docs/basic_setup/index.md)
  and ran `async_worker_rs`. It was then NanaCoin's S2 test bank until October 19, 2026.
- `80:65:99:f0:7b:68` was the first housemetrics collector. It became the `ops.local` web host later.

### S3 N16R8

- **`ac:a7:04:2c:2c:04`** ran [`hello_wifi_s3_py`](../demos/hello_wifi_s3_py/README.md) first, and the
  measurements on the [S3 page](BOARD_SKILL_ESP32_S3_N16R8.md) come from it. It arrived with the wrong
  MicroPython build. In its first spot it read −77 to −81 dBm.
- **`ac:a7:04:2c:29:9c`** was the household Mastodon server until October 21, 2026. It was then fully erased
  for party, with no backup. After an update it often stays dark until someone presses RESET.
- **`a4:cb:8f:d3:4e:a4`** holds the household's real mail, and there is no second copy.
- **`a4:cb:8f:d5:21:88`** took over the issue tracker from the 2-inch touch board on October 31, 2026.

### S3 Touch LCD 2: `28:84:85:88:ce:28`

- It ran the issue tracker before Neonleaf. It has a 62,534,975,488-byte microSD card and no camera or battery.
- Its Wi-Fi was weak at the desk: −91 dBm.
- Neonleaf kept the tracker's partition table and wrote only `ota_0`. **The other app slot still holds old
  firmware, so it is not a rollback for the reader.** Restoring the old tracker here would put a second
  `ops-api.local` on the network.

### S3 Touch LCD 1.47: `28:84:85:b1:70:e4`

- Wi-Fi is weak where it lives: −80 to −84 dBm. No battery.

### C6 LCD 1.47: `ac:eb:e6:1e:13:40`

- It ran [`screen_info`](../demos/screen_info/README.md), then minicloud, and now Game Matcher.
- It has **8 MB** of flash (an FH8 chip), not the 4 MB in Waveshare's listing.
- Early on it needed 5 to 10 tries to join Wi-Fi. A missing board once turned out to be a loose USB cable.

### P4 WIFI6

- **`e8:f6:0a:e3:6f:a2`** has been the household Mastodon server since October 21, 2026. It is
  chip revision v1.3, so it needs a different build from the others.
- **`e8:f6:0a:e8:1d:6e`** is revision v3.2 and has CH343 serial `5CF7153817`. Its Wi-Fi chip shows up as `dc:1e:d5:8e:c8:f8`.
- **`80:f1:b2:d7:33:91`** has CH343 serial `5CF7153460`.

## Backups

Full-flash images stay on the build PC and out of git. **Keep them private: any that isn't a factory image
contains Wi-Fi passwords and app data.** Restoring one at address zero replaces everything on the board, so
check the MAC and the hash first.

| Image | Board | SHA-256 |
|---|---|---|
| `factory-backups/esp32s3-touch-lcd-1.47-28848ab170e4.bin` | S3 Touch LCD 1.47, factory | `06822bf927ecfb4f319183fcc5c6995d866b804c7d1aa079429b44e67fbd8b64` |
| `factory-backups/esp32s3-touch-lcd-2-288488ce28.bin` | S3 Touch LCD 2, factory | `18ea27787cf75099633258738d60b671a09f5b81684235c05942e3fbcf4cc24a` |
| `factory-backups/reader-before-28848588ce28-20261220.bin` | S3 Touch LCD 2, issue tracker with its data and credentials | `5e97cfd609cf461406ddb4fec26227e520616dfb221f10369bff515404fd0403` |
| `factory-backups/screen-s3-a0f262e3a5c4.bin` | The unidentified screen, factory | `254d196beee246bf1ff9daef068c67945aeb540495bcc97a7b2d8e169695414f` |
| `demos/screen_info/factory-backup.bin` | C6 LCD 1.47, factory | not recorded |
| `thumbos/.local/backups/80f1b2d7260e-original.bin` | P4 WIFI6, factory. Two other P4s matched it exactly | `c2d4ac0f25246b053d4d25f62580578a5f2b2a37002f7cda7a9d3a548702fde0` |

## The unidentified screen

`a0:f2:62:e3:a5:c4` appeared on COM17 on December 20, 2026. It is a bare thumb-drive shape with a tiny display
that shows its own parameters and Wi-Fi scans.

- **Measured:** ESP32-S3 v0.2, 8 MB PSRAM, 16 MB quad flash, USB `303A:1001`.
- **Its firmware:** an Arduino app (ESP-IDF 4.4.5) with TFT_eSPI and LVGL.
- **Best guess:** a [LilyGO T-Dongle-S3 Plus](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-s3-plus/),
  which matches the memory and shape. Other dongles do too. The screen controller, resolution and pins are
  unconfirmed, so check the markings before choosing a driver.
