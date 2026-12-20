# Shoji Media Player

See [sprints 28–29](wifi.md) for simultaneous playback tests and direct File Manager access.

The P4 reads compressed video from its SD card and serves it over Wi-Fi. The viewing device handles decoding. The Windows helper verifies the board's HTTPS certificate and relays the response to a browser on this PC. It never serves the source folder. USB can locate Chonkster after an address change. Video bytes travel over the network.

![The desktop player with sample titles](player.png)

## Restricted and public libraries

**The default library belongs to matt.** New top-level videos sync into `/thumbos/Restricted` on the SD card. This folder sits outside Files, Trash and Staging. File Manager, the file REST routes and the public viewer cannot browse it. The Windows Media Player supplies the local matt credential automatically. Press **Show titles** to load the list. **Hide library** or Escape stops playback, clears the list and conceals names. This is a privacy screen. Local processes can still read from the relay while it runs, and the files are plaintext on the removable card.

The separate **public** library lives at **D: → Media** under `/thumbos/Files/Media`. It uses the viewer credential. Public means shared with media viewers and authorized SD users. It still requires sign-in on the LAN. Put only intended shared files in `C:\github\NAS_MEDIA\Public` and use `make media-sync-public`. Public sync never enumerates the parent folder. Restricted sync skips any basename also present in Public, leaving the top-level source untouched. Only the file inside Public is sent to shared viewers. If two different files have the same name, give the restricted one a distinct name. Direct native File Manager playback chooses this shared library. For each library, read and upload credentials and staged filenames are independent.

On the first SD mount after this upgrade, a legacy Media folder containing only supported videos becomes Restricted by a directory rename. Its files stay on the same card. A mixed legacy folder causes the mount to stop for review. Subsequent boots leave the new shared Media folder alone. Keep the Restricted directory on the card even if it is empty.

## First play

Run these commands from `thumbos` in Git Bash.

```bash
make media-sync
make media
```

**Media Player** is also available beside **Open window** when File Manager is selected in `make manager`. The launcher opens a local browser tab. Leave the launcher running while you watch. You can use the player without also opening File Manager.

Press **Show titles**, then choose a title or press **Play**. In native File Manager, opening a supported file from **D: → Media** selects that title in the browser. Press **Play** when ready. Use the browser's timeline to seek. The separate **Stop** button unloads the stream. **Previous** and **Next** use the filtered library. Refresh the library after a sync. The player never starts a title just because you loaded the page.

| Command | Behavior |
|---|---|
| `make media-sync` | Copy top-level videos from `C:\github\NAS_MEDIA` to matt's restricted library |
| `make transfers` | Open the [interactive upload queue](devices.md) |
| `make media-sync-usb` | Use the exclusive Chonkster USB adapter for the restricted library at 921,600 baud |
| `make media-sync-public-usb` | Copy only videos in the Public subfolder over USB |
| `make media-sync-public` | Copy only videos in the Public subfolder to the shared library |
| `make media-public` | Open the shared player |
| `make media-sync MEDIA_DIR='D:/Movies'` | Use a different source folder |
| `make media` | Open the player on this computer |
| `make media-serve` | Serve the local relay at [127.0.0.1:3112](http://127.0.0.1:3112/) without opening a tab |
| `make media-info` | Print Chonkster's direct HTTPS address, certificate fingerprint and viewer password file location |

Optionally set `MEDIA_FILE` to one exact basename in the selected source folder. Use `MEDIA_IP` to supply a new board IP and `MEDIA_PORT` to change the local browser port. The Windows helper remembers the last verified IP. If that address fails, it looks for `chonkster.local` advertising HTTPS on port 8443 via mDNS. As a fallback it requests `media_status` on the local bridge or looks for Chonkster's specific USB adapter. A successful TLS check updates the cache. No browser credential is included in the URL.

## Library and sync semantics

Sync is additive and nonrecursive. It accepts MP4, M4V, WebM, OGV and MOV files. Actual playback depends on your browser's codecs. The current transfer limit is 2,147,483,647 bytes per file. Sync reports and skips empty or oversized videos, continuing with other eligible files. The browser lists up to 512 videos. Use an MP4 with H.264 video and AAC audio for the tested playback path.

Every sync computes a SHA-256 digest before sending any file data. Each HTTPS PUT carries a bounded piece, offset, total size and digest. The P4 checks free space and the current offset, appends to staging and flushes before reporting progress. A final on-card checksum is required before publishing. Repeating sync verifies existing content, skips matches and refuses to replace a different file under the same name. Resolve naming conflicts before retrying, for example by choosing a different local filename. Removing a source file never deletes the copy on the board.

The default batch is 4 MiB over Wi-Fi or 128 KiB over USB. On unreliable networks, try `make media-sync MEDIA_BATCH_KIB=1024`. Valid sizes are 32 to 4096 KiB. The final checksum reads the entire file back on the card and can take several minutes after the last batch. Wait for the verification message before disconnecting power.

A disconnected upload can resume from its last stored offset on the next attempt. Unfinished files stay in the managed Staging directory. A new digest starts a different transfer. Active media requests hold the SD volume busy. Stop playback and finish sync before ejecting or changing write protection. File Manager's internal flash remains independent.

## Privacy and deployment

`make firmware` generates local credentials under the ignored `.local/media/` directory and reuses them on subsequent builds. The read credential is separate from the upload token. The device certificate and key are specific to this build tree. Keep the generated files, build outputs and flash images private. The board does not encrypt the card, and physical access to flash or USB is a separate trust boundary.

For Wi-Fi, set `THUMBOS_WIFI_SSID` and `THUMBOS_WIFI_PASSWORD` before building, or point `MINIFRAMEWORK_ENV` at the shared household dotenv file. The default is the same local Mastomini file documented for HouseMetrics. Only the Wi-Fi settings are used. With no configuration the USB path remains available. Use [the app-only deployment procedure](p4.md) for firmware changes. Rebuild the firmware to rotate embedded credentials.

**For another client on the LAN**, the board itself serves the same player over HTTPS on port 8443. Use `make media-info` for its address. The certificate is for `chonkster.local` and uses a private root. A client needs working local name resolution and certificate validation before sign-in. For the restricted library use `matt` with `.local/media/matt.token`. For the shared library use `viewer` with `.local/media/read.token`. Keep both upload tokens on the sync PC. Use a fresh private browser session when switching accounts. With the sprint 30 firmware, [Trusted Devices](devices.md) offers browser approval and individual revocation without distributing a library password. The Windows helper handles this automatically without changing system trust. Do not expose the board to the public internet.

The Windows relay binds to loopback only and allows GET and HEAD for the player, library and videos. Its browser access lasts for the lifetime of the helper. Other local processes on the PC can access the active relay. Close it when finished.

## Interfaces

| Route | Access | Result |
|---|---|---|
| `GET /` | Viewer | Built-in player |
| `GET /api/media` | Viewer | JSON list of name, ID and byte length |
| `GET /video/{id}` | Viewer | Video with single HTTP byte-range support, including suffix ranges |
| `HEAD /video/{id}` | Viewer | Size and range support without video bytes |
| `GET /api/sync/{id}` | Uploader | Durable offset or verified completion for the supplied digest |
| `PUT /api/sync/{id}` | Uploader | Stage a piece, verify and publish at the end |

IDs are URL-safe Base64 encodings of one validated filename. Keep request logs private. There is no network delete or overwrite endpoint.

## Hardware verification

On December 19, 2026, sustained Wi-Fi uploads exposed SD CRC and timeout errors in four-bit mode. The P4 shares an SDMMC controller between its C6 radio and the removable card. The working setup uses one-bit SD, four-bit C6, a common 20 MHz clock, aligned I/O and 4 MiB upload batches buffered in PSRAM.

The interrupted transfer resumed at byte 67,895,296. Upload throughput averaged about 4.85 Mbit/s before verification. Chonkster read all 378,873,213 bytes from SD, matched the SHA-256 digest and published one file. After the application update, discovery worked over mDNS once the radio was online. An immediate post-reset search can miss the board. Allow time for Wi-Fi to reconnect.

Edge played a 1280 × 720 MP4 lasting 48 minutes 24 seconds. Its average bitrate was 1.04 Mbit/s. The first timed 8 MiB request delivered 4.97 Mbit/s including HTTPS setup. Tests compared byte ranges at the start, middle and end against the source. Playback advanced five seconds in 8.2 seconds from the first click, then five seconds in 5.9 seconds after seeking to 55%.

A second run measured 5.41 Mbit/s over 8 MiB. After seeking, a 60-second playback sample took 60.028 seconds with zero buffering events and one dropped frame. This measures a single viewer on this LAN. The [two-viewer test](wifi.md) followed this run. Full-length playback and direct phone playback remain untested.

To repeat the checks, install Playwright Core with Edge available and run these from `thumbos` with `playwright-core` on the Node module path.

```bash
make check
make build
node tests/player.cjs --fixture
CARGO_TARGET_DIR=target/desktop cargo test --locked --lib live_media_discovery -- --ignored
node tests/player.cjs --minute
```

The fixture runs without hardware. The final two tests require a running P4. The player, streaming stress and heap tests default to the shared library. Put the corresponding source in `NAS_MEDIA/Public`. Pass `--private` to the Node scripts to opt in to the restricted library instead. The minute check needs a minute of video after the seek. It runs muted and headless. Only fixture data is used for screenshots.

![Player at phone width with sample titles](player-mobile.png)

## Shared reference video · December 19, 2026

A copy of `tears_of_steel_720p.mp4` lives in `C:\github\NAS_MEDIA\Public`. The original remains at the top level. The video is shared with the viewer account. The transfer paused after three packet checksum failures while the Wi-Fi benchmark was running. It resumed from 52,428,800 bytes on the next firmware, using 128 KiB packets. The board checked the entire 76,435,802-byte file before publishing it. The public listing contained just this file. The SD file list showed Media and did not show Restricted.

The muted Edge test reported 862 × 360 and 734 seconds despite the filename. It checked ranges from the start, middle and end against the PC copy. HTTP range responses delivered 2.37 Mbit/s over 1 MiB and 1.89 Mbit/s over 8 MiB including TLS setup. Reaching five seconds of playback took 10.85 seconds. Seeking to 55% and playing five more seconds took 10.11 seconds. Pause and stop both worked.
