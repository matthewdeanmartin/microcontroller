# Storage sprints 25–27

These changes shipped together to Chonkster on December 19, 2026. This milestone used the USB bridge for general file operations and Wi-Fi for the [media service](media.md). [Sprints 28–29](wifi.md) added authenticated Wi-Fi file access.

## 25 · Copy a file between drives

Run `make board` from Git Bash in `thumbos`, or open **File Manager** from Program Manager. Mount the SD card first. Select a file and choose **Copy to D:** for the SD root or **Copy to S:** for the flash root. In the earlier Windows styles, use the File menu. The DOS styles put this operation on the Drive menu. Shoji Web shows it with the other item actions.

The command copies a single file to the other drive's root. It accepts a source in a subfolder, leaves the original in place and rejects name collisions. To organize the verified copy, use Cut and Paste on the destination drive. To remove the original after verifying the copy, use the separate Trash command. Existing clipboard commands and Commander pane transfers stay on one volume.

Chonkster checks available space including a 64 KiB reserve, locks both volumes against writes and ejects, and stages the result in 16 KiB steps. File data stays on the device. The display advances each step and shows separate copying and verifying counts. The device syncs and closes the staging file, reopens it and checks its length and SHA-256 against the bytes read from the source. Only a verified file appears in the destination. Cancel, disconnect or a checksum error discards the stage when the session ends. An abrupt power cut may leave staging data. Cross-volume copies cannot resume.

The on-device test first cancelled each direction, confirmed eject was refused and checked that no final name appeared. It then completed the copy and downloaded both sides for comparison. The test used the existing 69,300-byte Shoji sample on flash and a new 32-byte REST sample on SD. Unit tests also cover empty files, exact block boundaries, an intentionally corrupted stage, disconnects and destination protection.

## 26 · Loopback REST

Run `make bridge` for the board or `make sim` for a disposable PC drive. You can also use the bridge already running under File Manager. On the board the base URL is `http://127.0.0.1:3111/api/v1`. The simulator defaults to 3110 and supports only the flash routes. Keep this service on loopback. Any local process can access it. The Host and browser origin checks and the custom write header help prevent unwanted cross-site requests. They do not authenticate local users.

### Examples for Git Bash

```bash
base=http://127.0.0.1:3111/api/v1
curl -fsS "$base/flash"
curl -fsS "$base/sd/folders"
curl -fsS -G --data-urlencode 'q=Shoji' "$base/flash/folders"
curl -fsS -G --data-urlencode 'path=Shoji sample.txt' "$base/flash/files" -o sample.txt
curl -fsS -X POST -H 'X-ThumbOS: 1' "$base/sd/folders?path=Inbox"
curl -fsS -H 'X-ThumbOS: 1' -H 'Expect:' -T sample.txt "$base/sd/files?path=Inbox/sample.txt"
```

Substitute `flash` or `sd` for `V` below. Paths are slash-separated, URL-encoded relative names under the managed Files directory. The bridge rejects absolute paths, invalid components and paths deeper than 32 components. The same storage code validates each component again on the device. For uploads use a known Content-Length and disable Expect and chunked encoding. Send `X-ThumbOS: 1` for every change.

| Method and route under /api/v1 | Result |
|---|---|
| GET /V | Capacity, free space, mounted state, write policy and scan information |
| GET /V/folders?path=Documents&q=note&page=0 | Entries, total and zero-based page of up to 64 matches. All parameters are optional. |
| POST /V/folders?path=Inbox | Create a folder |
| GET /V/files?path=Inbox/note.txt | Stream file bytes |
| PUT /V/files?path=Inbox/note.txt | Create from raw bytes. Send optional X-SHA256 hex to check the source. Returns byte count and SHA-256. |
| POST /V/rename?path=Inbox/note.txt&name=edited.txt | Rename within the parent |
| POST /V/trash?path=Inbox/edited.txt | Move to Trash |
| GET /V/trash?q=edited&page=0 | List Trash |
| POST /V/restore?path=edited.txt | Restore to the volume root |
| PUT /V/protection?enabled=true | Set write protection. Use false to allow writes. |
| POST /V/scan | Start inventory. Poll GET /V for results. |
| POST /V/eject or POST /V/mount | Explicitly change mount state |
| GET /resources | USB-only internal, DMA and PSRAM heap statistics in bytes |

Requests use one of four File Manager sessions and release it at completion. A read of an ejected SD card returns a conflict until an explicit mount. The bridge never automatically retries a write. It streams files in bounded Shoji chunks and validates transfer offsets and upload checksums. There is no overwrite or permanent delete operation. The Wi-Fi media sync tool remains the faster way to send large videos.

### Measurements on COM4

On the final firmware after an SD inventory scan, for each workload, `tests/storage.cjs` warmed each route once, then alternated ten timed calls per interface. Shoji used a persistent WebSocket. REST opened a fresh loopback HTTP connection and display session per call. Both shared the same UART, firmware and files. Bytes below are response bodies at the PC, excluding headers and framing. The export includes all Shoji replies with Base64 encoding. The bridge still exchanges Shoji views with the P4 internally.

| Workload | Shoji median | REST median | Shoji bytes | REST bytes |
|---|---:|---:|---:|---:|
| Flash root | 40.6 ms | 54.4 ms | 1,804 | 404 |
| Flash free space | 40.0 ms | 54.6 ms | 1,804 | 114 |
| Flash search | 34.6 ms | 88.9 ms | 1,617 | 201 |
| Export 69,300 bytes | 1,080.1 ms | 1,113.6 ms | 92,536 | 69,300 |
| SD root | 42.0 ms | 93.9 ms | 1,839 | 343 |

Shoji had lower latency for these interactive requests. REST let a script ask for less data and download raw bytes. Search and SD selection cost extra serial round trips in this adapter. A native P4 REST implementation could give different results. This test does not compare Angular rendering with Shoji.

## 27 · Direct HTTPS hosting and memory

The C6 carries Wi-Fi traffic and the P4 handles TLS, range requests and the SD filesystem. A viewer credential reads the media collection. A separate upload token stages new videos. The private project CA authenticates the board. General file operations and memory counters are unavailable to either media credential.

The first firmware launched a new thread for each HTTPS connection. A sequence of 30 authenticated library reads showed a sustained decline of roughly 160 bytes of internal RAM per connection after warm-up. Two minutes idle did not recover it. The revised build keeps three HTTPS workers and passes sockets through a bounded channel. This reserves about 145 KiB up front. Free internal RAM after warm-up was 276,223 bytes at both requests 6 and 30.

On the revised firmware, two separate 16 MiB authenticated reads over Wi-Fi delivered 4.67 and 5.32 Mbit/s including connection setup and concurrent USB polling. The test collected 89 and 78 memory samples respectively. Values below are bytes. DMA-capable memory overlaps internal memory and must not be added to it.

| Pool | Before first read | Lowest sampled free | Smallest observed largest block | After second read |
|---|---:|---:|---:|---:|
| Internal | 276,223 | 245,735 | 135,168 | 247,855 |
| Internal DMA | 236,023 | 205,519 | 135,168 | 207,659 |
| PSRAM | 33,429,324 | 33,301,172 | 33,030,144 | 33,429,324 |

The ESP-IDF low-water counters after the second run were 240,927 bytes of internal RAM, 201,619 bytes of internal DMA and 33,295,484 bytes of PSRAM. They include activity since boot. File Manager stayed responsive during streaming. After the first stream, internal RAM settled at 247,855 bytes. It remained at that level after the second stream and at all five subsequent six-request checkpoints. This is short-run evidence for one viewer. Test long sessions and concurrent viewers before expanding direct hosting. The smaller internal heap and largest contiguous block matter even with plenty of free PSRAM.

## Repeat the checks

Run `make check` for the desktop suite. With the P4 bridge running and Node 22 or later, use these commands from `thumbos`. The storage test expects the existing Shoji sample on flash. The optional copy check adds sample files if absent. The heap test uses a library video of at least 16 MiB and the local viewer configuration. Run `make media-info` first if the cached Wi-Fi address has changed.

```bash
make storage-bench
node tests/storage.cjs --copy
make heap-test
node tests/heap.cjs --repeat
# With playwright-core available
node tests/board-web.cjs --copy-check
```
