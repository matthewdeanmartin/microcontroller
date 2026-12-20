# Chonkster over Wi-Fi · Sprints 28 and 29

Chonkster now hosts **File Manager, REST, Shoji and Media Player** on the P4. A USB cable can supply power. The file website and native Wi-Fi display can run without a serial connection or a PC hosting the files. All LAN connections use the same Chonkster certificate on port 8443. Each interface requires its own authorization.

## Start on this Windows PC

In Git Bash, change to `thumbos` and run `make wifi`. This opens Shoji Classic through an encrypted network connection, even if the USB adapter is plugged in. The connection indicator reads **Wi-Fi**. Existing themes, drive selection and verified cross-volume copies use the same application on the P4.

![Classic displaying the P4 over Wi-Fi](lan-shoji.png)

* `make manager` prefers Chonkster's known CH343 and falls back to Wi-Fi when that adapter is absent. If a USB cable is connected but the port is busy, use `make wifi`.
* `make wifi-bridge` leaves the PC relay running without opening Classic. The existing Shoji Web interface is then at [127.0.0.1:3113](http://127.0.0.1:3113/). Set `WIFI_PORT` to change this local port. Program Manager uses its own `BOARD_PORT`, normally 3111.
* `make board` selects USB. Use it for eject, mounting and write protection. An ejected card stays offline when a network client requests its contents.
* `make media` and `make media-sync` continue to use the separate [media service](media.md).

The native bridge checks the stored address, then tries mDNS. Set `MEDIA_IP` to the board's LAN IP if multicast is unavailable. The client still verifies the certificate for `chonkster.local` against the project CA. One authenticated bridge can carry up to four display sessions. Close unused bridges. A disconnected bridge releases its sessions. An idle bridge can time out after 100 seconds and reconnect on the next display handshake.

## Browse directly from a phone or a laptop

Open [Chonkster File Manager](https://chonkster.local:8443/api/v1/) on the same LAN. Keep the trailing slash. This page runs on the board and uses the direct REST routes. The original [Media Player](https://chonkster.local:8443/) is still at the site root.

The browser needs local name resolution and trust in this installation's private CA. Transfer **only the public certificate** `.local/media/ca.pem` from the build PC using a trusted channel if configuring trust on another device. Check the certificate and hostname before entering a password. The project makes no system trust changes. The native Windows client handles this itself. Do not forward port 8443 to the internet.

Use the account name from the table. Each password is the contents of its own file under `thumbos/.local/media/`. Start with **sd** to browse the card. Use a separate private browser session when switching roles because browsers may cache Basic authentication.

| Username | Password file | Access |
|---|---|---|
| sd | sd.token | Read files and Trash on D: |
| sd-edit | sd-edit.token | D: reads, upload, mkdir, rename, Trash and restore |
| flash | flash.token | Read files and Trash on S: |
| flash-edit | flash-edit.token | S: reads and file changes |

![Direct flash editor on a desktop](lan-files.png)

Select an entry and choose **Open** or click it again. Text preview supports UTF-8 files up to 64 KiB. Use **Download** for larger or binary files. Uploads create new files, refuse collisions and use staging. Cancelled uploads do not resume. Refresh after a lost connection, especially if the last block was already sent. Use the resumable media tool for large videos. The native bridge's additional `shoji.token` allows file operations on both drives. Keep that credential on the PC. The Windows loopback relay trusts local processes while it is running.

![Direct SD reader at phone width](lan-phone.png)

These are shared role credentials. The sprint 30 firmware supports [individual browser approval and revocation](devices.md). Keep tokens, the TLS private key and firmware images private. The key generation script preserves the existing credentials across builds. Changing a credential requires deploying the matching application image.

## Direct REST

The [file and folder routes](storage.md#26--loopback-rest) use the same request format on USB and Wi-Fi. For LAN access use HTTPS and Basic authentication. A role can address only its own volume. Drive administration, USB memory diagnostics and scan controls are excluded from the direct REST surface. All changes require `X-ThumbOS: 1`. Uploads use a known Content-Length and an optional X-SHA256 header. Existing media accounts have no access to these routes.

For example, this Git Bash command prompts for the SD reader password without putting it on the command line.

```bash
curl --cacert .local/media/ca.pem --user sd \
  'https://chonkster.local:8443/api/v1/sd/folders'
```

The native Wi-Fi bridge authenticates a TLS connection and upgrades it to Shoji/1. It exchanges the same framed requests and replies used on USB. The P4 owns the file sessions. The serial and network bridges keep separate session tables, so reconnecting one does not reset the other. Both use the same underlying drives. An open display connection occupies one of the three HTTPS workers. Two simultaneous video streams can use the remaining workers. Close an idle display or pause a stream if a new connection has to wait.

## Sprint 28 · What we measured

The test file was a 378,873,213-byte H.264/AAC MP4, 1280 × 720, 48 minutes 24 seconds, averaging 1.04 Mbit/s. Testing used this file because the larger 1080p source exceeded the **2,147,483,647-byte** limit. Media sync skips oversized or empty videos and continues with eligible files. The source directory is untouched.

The test cut off a range request after 256 KiB, resumed from the exact byte offset, then read the first and last 32 MiB concurrently. Every byte was checked against the PC copy, including an end seek. The revised firmware aligns sustained reads after an arbitrary offset and requests that the mains-powered C6 disable Wi-Fi power saving.

| Measurement | Initial run | Revised run |
|---|---:|---:|
| Resumed read | 2.01 Mbit/s | 5.85 Mbit/s |
| First reader | 1.27 Mbit/s | 2.41 Mbit/s |
| Second reader | 1.30 Mbit/s | 2.53 Mbit/s |
| Aggregate | 2.54 Mbit/s | 4.81 Mbit/s |
| Last MiB | 1.82 Mbit/s | 5.30 Mbit/s |

The power-saving experiment was reverted after persistent upload stalls. The sector-aligned read change remains. A further single-viewer run saw just 1.41 Mbit/s over 8 MiB and a shorter two-reader test measured 2.37 Mbit/s combined. These are individual runs on a shared LAN. They do not isolate the effect of the firmware changes. Two independent, muted Edge sessions played different positions in the file for 182.3 seconds of wall time. The first advanced 182 seconds with zero waits and zero dropped frames. The other advanced 180 seconds with one wait and two dropped frames. Both used the real board. This was a short concurrent playback test on one PC.

During streaming, the board refused a competing SD upload. Once the readers stopped, the SD editor created a 59,392-byte test file, verified the checksum and downloaded identical bytes. Repeating the upload under the same name returned a conflict. Storage tests simulate exhausted free space, truncated uploads and retry cleanup. The real card was never filled to capacity.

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

[Trusted Devices and Transfer Manager](devices.md) extend the LAN service. The [Accessories guide](accessories.md) covers the mini apps, command window, Git Bash CLI and encrypted protocol comparison. WebDAV remains on hold. Unattended jobs stay last.

## Direct mode and connection reuse · Sprints 40 and 43

See [Direct mode and measurements](sprints-39-47.md) for `make direct-on`, `make direct-off` and `make reuse-bench`. The access point replaces the household connection until switched back or rebooted. To opt into HTTP reuse, send `X-ThumbOS-Session: reuse` with each authenticated, bodyless HTTP/1.1 API GET. Respect the returned Connection header. The server allows up to eight requests with a two-second read timeout between them. Changes, errors and other services close the session.
