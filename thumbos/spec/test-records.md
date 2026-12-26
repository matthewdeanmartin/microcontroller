# thumbOS test and deployment records

Results of past checks, kept out of the guides in [docs](../docs/).

## Restricted library deployment · December 19, 2026

The app-only update at 0x700000 verified 1,395,520 bytes against SHA-256 `b83eda7390f98105668f7ef272692b2070ffd7385937b9fb297f8bc5e2e9803d`. The existing 378,873,213-byte video was visible to matt alone. Neither the shared viewer nor the ordinary SD listing returned the title.

## Sprints 28–29 deployment · December 19, 2026

The initial COM4 routine deployment wrote 1,377,552 bytes at 0x700000. Verification matched SHA-256 `6d9d56c0aae7738bc066801caf69fcad2d9b99dad97e79d02635764c0ddf96f8`. The Wi-Fi bridge read both volumes and the flash sample retained its prior SHA-256. [LAN setup and streaming results](../docs/wifi.md) include browser roles, service boundaries and measurements.

## Sprints 25–27 deployment · December 19, 2026

The COM4 routine update verified 1,323,088 bytes at 0x700000. Application SHA-256 was `a2096af1df629a99ee63374aa75c57dc21f88896070638196c75113b6e94ba18`. Both volumes remounted and the internal sample matched its prior digest. The [storage report](../docs/storage.md) includes two-way copy tests, the USB REST comparison and heap measurements under Wi-Fi load.

## Media deployment · December 19, 2026

After a full SHA-256 readback of the synced video on SD, the final application update enabled mDNS discovery. The verified image was 1,282,672 bytes at 0x700000, SHA-256 `f1bf2a4893a45fc275d0e7415e77127f4aea8229b18e14f3d0baf61b17445671`. Both drives remounted after reboot. The internal 69,300-byte sample retained its original SHA-256. The card had 62,150,803,456 bytes free.

The current firmware uses one data line on SDMMC slot 0. Slot 1 serves the C6 radio. Both interfaces run at 20 MHz. The [media guide](#hardware-verification) records the transfer and playback measurements.

## Sprint 24 deployment · December 19, 2026

The CH343 on COM4 matched Chonkster. The routine deploy verified the existing partition table and wrote 680,192 bytes at 0x700000. Readback matched SHA-256 `6696c0836062a1f66d58b70b626310abf7047d0749c7c25e2758f1ecc6055016`. The flash sample retained its previous checksum. No SD backup or format was performed.

The sprint 24 build used SDMMC slot 0 on fixed pins CLK 43, CMD 44 and D0 through D3 on 39 through 42, with four data lines, default clock and LDO channel 4. The small C component expands IDF's initializer macros and owns the host handles. Rust manages the sessions and file operations. IDF 5.5.3 reported FatFs result 13 with its stock build. The Git Bash build stages the SDK's FatFs component under `.local/fatfs` and enables exFAT there. The installed SDK stays unchanged. The same card then mounted with 62,530,912,256 usable bytes. Always build with `make firmware` so the local component exists.

## Earlier deployment receipt · December 19, 2026

The earlier flash-only update via Git Bash `make deploy` verified 621,712 bytes at 0x700000. The image SHA-256 was `4c40da632da8340313191376519d7d167926aa764b061c725bcafb49ac12bef8`. After reboot the bridge read the same sample SHA-256 `bcbca677f13df0349e93100765df19ddb6c6356aad7a61c2e6d36dbf7da88f2a`. Classic stayed connected during a second Web session. Chromium created Documents on the board, confirmed its date, and ran an inventory of two files and one folder. The original sample predates clock setup and displays as December 31, 1979 in the local timezone.

![Shoji Web on the physical P4](../docs/p4-web.png)

## Trusted Devices and Accessories deployments · December 19, 2026

Both deployments used the identified CH343 on COM4 and verified only the app slot at 0x700000. The first image enabled browser pairing and fixed-rate media USB. It verified 1,424,368 bytes against SHA-256 `47c86b30068811d73531d760144ea41eccb2da03c2915d126d9ccfb8e91d9f9f`. The second added conditional note saves and hardware readings. It verified 1,435,440 bytes against `fa5c93545192464ac783f5d1b1c21199d3e2e45b339512573ef6dd2e537da81f`. Both drives remounted. The initial P4 sample read 31.8 °C, 276,707 bytes free internal memory and 33,350,268 bytes free PSRAM. See [sprints 32–37](../docs/accessories.md).

## Sprints 39–47 · December 19, 2026

The app-only update on the identified COM4 CH343 verified 1,452,304 bytes at 0x700000, SHA-256 `999bd1613dbea0de4d7efae1e9f9b008a06a55f169f9e914285bc6da81c5093e`. The board returned to household Wi-Fi. See [setup, checks and resource measurements](../docs/chonkster-tools.md).

## Sprints 58–73 · December 20, 2026

The CH343 serial number, P4 MAC, revision 3.2, flash capacity and existing partition table matched the updater. The app-only deployment wrote 1,456,720 bytes at `0x700000`. Readback verified SHA-256 `6e9486850532ae6e84ee9ceb1e2f35f68e445b9cebbfca71d07bf64b24c79de1`. The image grew 4,416 bytes since sprint 47 and leaves 640,432 bytes of the 2 MiB slot. The SD volume reported offline before and after the update. Neither paused media transfer was started.

At 11 seconds after boot, the board reported 280,783 bytes free internal RAM, 240,975 bytes free DMA-capable RAM, 33,455,892 bytes free PSRAM, chip temperature 29.8 °C and station RSSI −74 dBm on channel 11. These are a single idle sample. The heaps can overlap. After closing and reopening the USB display session, the two-second alarm was elapsed and the stopwatch reported 2,297 ms. Both were cleared.

The desktop HTTPS smoke test read telemetry, verified that a flash read grant received 403 on a timer POST, armed a one-second alarm with the edit grant, checked expiry and cleared the timer. To repeat that live test, set `MEDIA_IP` to the verified P4 address and run `cargo test --locked --lib live_board_timer -- --ignored` from Git Bash in `thumbos`. It requires an idle stopwatch and alarm. The board timer uses monotonic time and the system clock is shared with the USB clock-setting path. See [household accessories](../docs/household-apps.md).

## Verification

```bash
make check
make build
CARGO_TARGET_DIR=target/desktop cargo test --locked --no-default-features
# Optional live smoke test. Creates the note described above once.
CARGO_TARGET_DIR=target/desktop cargo test --locked --test notes -- --ignored
```

The headless tests cover the parser, virtual paths, command history, completion, note conflicts, unsaved-edit guard, sensor conversion and sample limits. Live checks included both mounted volumes, the note round trip, browser pairing, hardware diagnostics and the encrypted comparison. The screenshots show the native layouts. Hardware removal during a write and a power failure between FAT renames were not tested.

## Test results · December 19, 2026

The desktop build passed formatting, Clippy and 46 default tests. The build without desktop features passed 26 tests. In an additional browser run, a 390 px Chromium window requested approval, received its cookie, retained the grant after reload and returned to the request page after revocation. That test ran against the shared Rust handler on a temporary store. A separate HTTP transfer test interrupted an 81,019-byte synthetic video at 32,768 bytes, resumed from the confirmed offset, compared the final content and verified a repeat upload without sending another block. The shared media directory stayed empty.

The 1,424,368-byte P4 application image fit the existing partition. This was a build check. See the [deployment log](../docs/p4.md) for images actually flashed and verified. A higher-speed USB experiment stalled the Windows COM4 driver. The current uploader and firmware use the existing 921,600 baud setting throughout. After the cable was reconnected, the live Chromium test paired a temporary browser on the P4, verified the SD reader and media grants, checked that flash and owner access were denied, then revoked the browser. The shared video resumed over USB from 52,428,800 bytes after an app-only firmware update, then passed the board’s full SHA-256 check.

## Sprint record

| Sprint | Delivered |
|---|---|
| 48 | One eframe host and an isolated egui context for each running application |
| 49 | Stacking, local coordinates, clipping, pointer capture, keyboard focus, movement and sizing |
| 50 | Minimize, maximize, restore, task switching, keyboard menus and close handling |
| 51 | Program Manager, Trusted Devices, Transfer Manager, Notepad, System Monitor, Temperature, Settings, Storage Cleanup and Command Window |
| 52 | File Manager, Documents, HouseMetrics and SRE Monitor with per-window connection details |
| 53 | Desktop shortcuts, task buttons, saved placement, stacking, focus, tiling and state restoration |
| 54 | One style selection propagated across open windows and shared controls |
| 55 | Windows 1 tiling, Windows 2 overlap, Windows 3.11 program management and Windows 95 Start menu and taskbar |
| 56 | DOS-style frames, menus, function-key strip, monospaced controls, existing specialized cell views and Commander panes |
| 57 | Registry-driven SDK hosting, [Drive Inspector](../apps/drive_inspector.rs), synthetic input tests and seven offline screenshot checks |

![Turbo Vision desktop with settings and keyboard menu, captured offline](../docs/fusuma-turbo.png)

## Verification

The live Git Bash check used a separate profile with the four household connections and four accessories requested. Windows reported a single responding Fusuma application and a responding background bridge. The first two screenshots above are from the live desktop. They predate the last input and menu refinements. The SD card stayed ejected and no library transfers ran.

For the desktop-only checks, run these commands from `thumbos`.

```bash
CARGO_TARGET_DIR=target/desktop cargo test --locked --offline --bin shoji-server fusuma
make desktop-screens
```

The [input tests](../src/bin/shoji-server/manager/fusuma/tests.rs) cover focus, clipping, menu click isolation, scaling, text editing, close veto, placement, restoration, app reuse and keyboard commands at two desktop sizes. The [screenshot script](../tests/desktop.sh) creates an isolated profile, suppresses network discovery and opens only local Settings and the menu. It verifies that all seven images exist and differ, then restores the standard build. Visual review still matters for clipping and color changes. The screenshots are not an exhaustive app-by-theme matrix.

## Hardware verification

On December 19, 2026, sustained Wi-Fi uploads exposed SD CRC and timeout errors in four-bit mode. The P4 shares an SDMMC controller between its C6 radio and the removable card. The working setup uses one-bit SD, four-bit C6, a common 20 MHz clock, aligned I/O and 4 MiB upload batches buffered in PSRAM.

The interrupted transfer resumed at byte 67,895,296. Upload throughput averaged about 4.85 Mbit/s before verification. Chonkster read all 378,873,213 bytes from SD, matched the SHA-256 digest and published one file. After the application update, discovery worked over mDNS once the radio was online. An immediate post-reset search can miss the board. Allow time for Wi-Fi to reconnect.

Edge played a 1280 × 720 MP4 lasting 48 minutes 24 seconds. Its average bitrate was 1.04 Mbit/s. The first timed 8 MiB request delivered 4.97 Mbit/s including HTTPS setup. Tests compared byte ranges at the start, middle and end against the source. Playback advanced five seconds in 8.2 seconds from the first click, then five seconds in 5.9 seconds after seeking to 55%.

A second run measured 5.41 Mbit/s over 8 MiB. After seeking, a 60-second playback sample took 60.028 seconds with zero buffering events and one dropped frame. This measures a single viewer on this LAN. The [two-viewer test](../docs/wifi.md) followed this run. Full-length playback and direct phone playback remain untested.

To repeat the checks, install Playwright Core with Edge available and run these from `thumbos` with `playwright-core` on the Node module path.

```bash
make check
make build
node tests/player.cjs --fixture
CARGO_TARGET_DIR=target/desktop cargo test --locked --lib live_media_discovery -- --ignored
node tests/player.cjs --minute
```

The fixture runs without hardware. The final two tests require a running P4. The player, streaming stress and heap tests default to the shared library. Put the corresponding source in `NAS_MEDIA/Public`. Pass `--private` to the Node scripts to opt in to the restricted library instead. The minute check needs a minute of video after the seek. It runs muted and headless. Only fixture data is used for screenshots.

![Player at phone width with sample titles](../docs/player-mobile.png)

## Shared reference video · December 19, 2026

A copy of `tears_of_steel_720p.mp4` lives in `C:\github\NAS_MEDIA\Public`. The original remains at the top level. The video is shared with the viewer account. The transfer paused after three packet checksum failures while the Wi-Fi benchmark was running. It resumed from 52,428,800 bytes on the next firmware, using 128 KiB packets. The board checked the entire 76,435,802-byte file before publishing it. The public listing contained just this file. The SD file list showed Media and did not show Restricted.

The muted Edge test reported 862 × 360 and 734 seconds despite the filename. It checked ranges from the start, middle and end against the PC copy. HTTP range responses delivered 2.37 Mbit/s over 1 MiB and 1.89 Mbit/s over 8 MiB including TLS setup. Reaching five seconds of playback took 10.85 seconds. Seeking to 55% and playing five more seconds took 10.11 seconds. Pause and stop both worked.

### Live checks

The collector reported 53 series across HouseMetrics, Mastomini Bots and NanaCoin. Showing counters collected from another board does not connect Shoji to that board's app. Both S2s reported healthy status, and their compressed Angular pages returned HTTP 200. No resets, writes or changes to either board.

On this PC and LAN the 15-minute chip-temperature chart showed the following timings. These are a single small sample with hostname verification and the address override. The browser used a fresh Playwright context. The Rust test used a new HTTP client.

| Measurement | First load | Three warm refreshes |
|---|---:|---|
| Angular navigation to visible chart, then Refresh through two animation frames | 13,716 ms | 320, 350, 399 ms |
| Rust HTTPS through egui layout and tessellation | 1,272 ms | 177, 182, 287 ms |

The Rust numbers exclude process startup, GPU presentation and user input dispatch. Angular includes site downloads, browser rendering and automation overhead. These results support trying a native monitor for frequent checks. They do not isolate the cost of REST or establish a general speed ratio.

Run `make check` for layout and controller tests. The native probe and optional Angular test use real, read-only requests.

```bash
export SHOJI_HM_IP=192.168.1.157
CARGO_TARGET_DIR=target/desktop cargo test --locked --bin shoji-server live_metrics -- --ignored --nocapture
NODE_PATH="$(cd ../../remotestorage/node_modules && pwd -W)" node tests/metrics.cjs
```

The browser test needs playwright-core, Chromium and household certificate trust. The next proposed sprint is a launcher with saved endpoints and clear device identities. The S2s illustrate why role and hardware address are better permanent labels than an IP address or COM number.

## Verification

* `make check` passed formatting, Clippy and 25 default Rust tests. `make documents-test` exercised a temporary remoteStorage account. The live registry, Documents, HouseMetrics and SRE probes passed separately.
* SRE fixture tests covered sign-in, protected reads, expiry, rate limiting, logout, tracker isolation and rendering all five tabs at minimum window size. On the actual bot, all three anonymous requests returned HTTP 401. The public tracker returned zero open SRE issues. The live operator login remains untested. The bot needed no firmware update.
* A temporary desktop restored four application windows plus the launcher and USB bridge. Four placement files were written. A second launcher did not create duplicates. Discovery varied from about 4.5 to 18 seconds. One direct HouseMetrics cold request took 15 seconds. Warm requests through layout took 147–182 ms on that run.
* With a bridge running, `node tests/board.cjs --sd` reads both volumes. Adding `--write` creates the 41-byte SD sample if absent and tests transfer, busy eject, remount, stale sessions, protection and inventory. The 69,300-byte internal sample retained its checksum. The card was neither backed up nor formatted. Physical removal during a write remains untested.
* With Playwright available through `NODE_PATH`, `node tests/board-web.cjs` verified both volumes and five web styles on the P4. `node tests/browser.cjs` covered the simulator and mobile width.

## Sprints 25–27

The [storage report](../docs/storage.md) covers verified copies between flash and SD, the loopback file and volume REST API, timings against Shoji, and memory use during direct HTTPS streaming. [Shoji Media Player](../docs/media.md) runs directly on Chonkster over Wi-Fi. The USB bridge remains available for drive administration.

## Sprints 28–29

The [Wi-Fi report](../docs/wifi.md) covers interrupted reads, concurrent video playback, low-space handling, the encrypted Shoji link and direct per-volume browser access. Program Manager uses the existing USB adapter when present. Without the adapter it locates Chonkster over Wi-Fi.

## Sprints 30–31

[Trusted Devices and Transfer Manager](../docs/devices.md) add browser approval and revocation on Chonkster, along with a desktop upload queue. Their launcher buttons open independent utility windows. Neither the queue nor pending approvals go into the saved desktop.

## Sprints 32–37

The [Accessories guide](../docs/accessories.md) covers Notepad, System Monitor, Temperature, Settings, the Git Bash CLI and the native command window. A paired TLS comparison measured a median 36.9 ms for a listing on an existing Shoji session and 279.2 ms over the current HTTPS resource API.

## Verification and next work

```bash
make check
make stream-test
node tests/lan.cjs
# With playwright-core on NODE_PATH and Edge installed
node tests/lan-web.cjs
PLAY_SECONDS=180 node tests/player.cjs --pair --private
# With make wifi-bridge running in a second terminal
BOARD_PORT=3113 node tests/board.cjs --sd --wifi
```

The LAN test expects the prior Shoji samples. The optional `--write` argument to `tests/lan.cjs` creates the SD test file if missing. The browser test pins this build's public key in an isolated browser and tests both 390 px and 1100 px layouts. A physical phone's trust setup and a fully cable-free cold boot remain to be verified.

[Trusted Devices and Transfer Manager](../docs/devices.md) extend the LAN service. The [Accessories guide](../docs/accessories.md) covers the mini apps, command window, Git Bash CLI and encrypted protocol comparison. WebDAV remains on hold. Unattended jobs stay last.

## Release checks and next work

The default test run passed 57 tests and the reduced-feature run passed 30, with overlap. Formatting, Clippy, the browser pairing fixture, both player fixtures and the Windows build passed. The [board log](../docs/p4.md) records the app-only deployment. No SD performance tests ran.

Keep bulk import with the PC reader as the next storage task. Verify the native connector and run a small Direct-mode comparison before deciding on more transport work. WebDAV stays on hold and unattended jobs stay last.

## Household sprints 11–16

| Sprint | Delivered | Verification |
|---|---|---|
| 11 | Identify the two services and establish a baseline | 13 original board checks, P4 flash sample readback |
| 12 | Extract the [Shoji data model](../shoji-model/src/lib.rs) and add a paged directory view to the manager | Real HTTP smoke checks for account isolation, invalid paths and revisions |
| 13 | Native HTTPS worker, sign-in, sign-out, quota and document operations | `make documents-test` uses a temporary manager, two API surfaces and no household credentials |
| 14 | Independent Windows launchers and style-specific commands | `make check` exercises all seven layouts, password clearing and selection isolation |
| 15 | Refresh the local framework build and verify coexistence | Rust, restart, remoteStorage.js, Angular and P4 regression checks |
| 16 | Hardware rollout and performance comparison | See the [rollout notes](../docs/household.md#rollout) and measurements below |

## Notes that were in the guides

**board-served.md.** The December 20 app-only update on COM6 used 2,649,696 bytes of the 4 MiB application partition. The board reconnected with setup complete, clock synchronized and health OK. The Angular entry point, REST listings and guest screens returned successfully. The public listings retained four clubs and six events. Live checks used reads only after the update. Authenticated changes were tested in memory.

**board-served.md.** The S3 passed live checks for certificate identity, catalogue discovery, guest navigation, health and all three mail listeners on December 20. Disposable mailboxes covered login, paging, sign-out and account isolation. Live checks did not open personal mail.

**p4.md.** The December 20 catalogue update on COM4 verified 1,466,752 bytes at 0x700000. The application SHA-256 is `1627f33af2602d56ece624146dc3be16710ce4df4b1c4e79dc17933faf91c289`. The native USB hello and status, Wi-Fi discovery, guest screen and authenticated internal flash listing worked. The authenticated SD request returned 409 (offline), so the media discovery test reached the listener and received 503 for the index. See [service discovery and access](../docs/household-boards-2.md).

**household.md.** On December 19, 2026 the S3 on COM25 matched the remoteStorage board identity. The existing project references the local miniframework checkout directly. Rebuilding with that checkout and Shoji produced build `20261219185709`, 2,413,008 bytes in the 3 MiB application slot. Both data backup checksums and the flash write verified. After reboot, the store reported zero accounts and zero documents. All 15 live board checks passed, including Shoji advertisement and HTTP 401 on anonymous access.

**household.md.** The Windows display passed 17 default tests and both separate integration tests. The native HTTPS probe passed using the hostname. The P4 returned its 69,300-byte sample intact, and the simulator browser workflow passed. The two native windows ran at the same time, one connected to the USB bridge and the other to the S3 on port 443. The bridge now discards a failed serial handle and requires a new handshake before accepting work on a replacement connection. A physical hot-unplug during a transfer remains untested.

**household-apps.md.** **Hardware during these sprints** was verified on Chonkster. For the newer Party and Mastomini checks see [board-served Shoji](../docs/board-served.md). See the [deployment receipt](../docs/p4.md). The [desktop overview](../docs/fusuma.md) explains window management and keyboard shortcuts. Live login and delivery on the household services remain to be checked when the boards are available.
