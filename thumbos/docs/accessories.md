# Shoji Accessories · Sprints 32–37

Run `make manager` from `thumbos` in Git Bash. The **Accessories** menu opens independent Windows applications. The P4 owns the files, authorization, revision checks and sensor readings. Windows handles editing, rendering, charts and command parsing. Each utility uses Chonkster’s direct authenticated HTTPS API and the existing local credentials. The USB display bridge can stay closed. See [Wi-Fi setup](wifi.md) and [pairing](devices.md).

![Program Manager with Accessories](manager.png)

## 32 · Notepad

`make notepad` opens an empty document. Type a path such as `/flash/packing list.txt`, edit the text, then click **Save As**. Use **Browse** to navigate folders or type an existing path and click **Open**. Ctrl+S saves. Change the path to save a copy. A new destination must be vacant. The editor asks before discarding modified text. Files are stored in ordinary File Manager folders. They inherit the sharing policy of their drive.

![Notepad](notepad.png)

Notes support UTF-8 up to 65,536 bytes. A save stages the upload, verifies the length and SHA-256, and reads the saved bytes back to the client. When editing an existing document, the desktop sends the original SHA-256 in `X-Previous-SHA256` along with the new digest in `X-SHA256`. REST uses the same upload machinery as Shoji with a conditional `revise` event. During publication the board holds the drive lock and compares the original digest against the current file. If another editor changed it, save a copy under a new name. A normal PUT without the previous digest still refuses collisions.

FAT needs an empty destination for rename. The P4 moves the prior revision into Trash under a distinct backup name, publishes the staged copy and tries to restore the original on publication failure. An outage between renames can leave the previous copy in Trash. Recover it with File Manager. Each successful revision consumes backup space. Avoid repeated saves of large notes on limited internal flash.

The live test created `/flash/Shoji Notepad sample.txt`, verified a revision by reading it back, then confirmed that a stale save returned HTTP 409. The earlier copy is in Trash. The repeatable local test also covers read-only credentials, oversized revisions, a wrong checksum and staging cleanup.

## 33 · System Monitor and Temperature

`make monitor` charts free internal memory and reports internal, DMA-capable and PSRAM free bytes, low-water marks and largest free blocks. The DMA pool can overlap the internal pool. Never add the three readings together. Storage reports the space available on both volumes. A missing card shows as offline.

![System Monitor with live P4 readings](monitor.png)

`make temperature` reads the ESP32-P4 **die temperature**. Use HouseMetrics for room conditions. The P4 initializes its on-chip sensor through the installed ESP-IDF driver. If a reading is unavailable, the window reports that condition. Both windows keep the last 60 samples in memory and reset history when the board uptime goes backwards. Refresh manually or pause automatic reads. No logging service runs on the board.

![Temperature with a real reading](temperature.png)

The flash reader or editor grant authorizes `GET /api/v1/flash/resources`. The existing native `resources` event returns the same readings. Devices with only SD or media grants cannot use this diagnostic endpoint.

## 34 · Settings

`make settings` chooses the File Manager style, default drive and font size for new notes, monitor refresh interval and temperature unit. Click **Apply** to save for newly opened windows. **Reset defaults** only changes the form until you apply it. Settings are local to the PC. The style uses the existing `shoji-style.txt` preference. The other choices use `utilities.json` under the launcher settings directory, normally `%LOCALAPPDATA%\thumbOS`.

![Settings](settings.png)

## 35 · Git Bash

The executable wrapper builds the Rust client as needed and passes POSIX paths through Git Bash unchanged. No special terminal is required.

```bash
cd thumbos
./shoji help
./shoji ls /
./shoji ls -l /sd
./shoji cat "/flash/Shoji Notepad sample.txt"
./shoji df
./shoji sys
./shoji temp
```

Paths start at `/flash` or `/sd`. These are the same ordinary file trees as File Manager. There is no command here for the restricted library. `cat` accepts UTF-8 text up to 64 KiB. Use Transfer Manager for large uploads. Each CLI invocation starts in the virtual root. Use the command window for a persistent working directory.

## 36 · Command Window

Run `make shell`. Type a command and press Enter. Up and Down recall up to 128 commands from this window. Tab completes a command or a path prefix at the end of the line. A unique result escapes spaces and appends a slash for folders. Multiple results print choices. History disappears when the window closes.

![Command Window](shell.png)

```bash
cd /flash
ls -l
cat 'Shoji Notepad sample.txt'
cd ../sd
pwd
df
history
```

The same Rust operations back both interfaces. Additional commands include `mkdir path`, `rename path new-name`, `trash path`, `restore /volume/name` and `echo`. Restore uses a name in the volume’s flat Trash and returns the file to the volume root. The window also supports `clear` and `exit`. The built-in parser understands single and double quotes and backslash escapes. It does not launch Windows processes, execute arbitrary code on the P4, expand variables, pipe commands or redirect output. The UI is a native window with scrollback and an input line.

## 37 · Encrypted Shoji versus direct REST

**Shoji retained its responsiveness with TLS enabled.** On this P4, a persistent encrypted session returned a repeated directory listing in a median 36.9 ms. The equivalent direct HTTPS listing took 279.2 ms. When a fresh TLS connection was required for both paths, the medians were much closer. The result supports keeping a session open for interactive work. REST remains convenient for individual resources, phones, downloads and utilities.

| Read workload | Shoji median | REST median | Shoji body | REST body |
|---|---:|---:|---:|---:|
| Flash listing, fresh TLS on both | 309.2 ms | 496.4 ms | 1,656 B | 404 B |
| Flash listing, reused Shoji session | 36.9 ms | 279.2 ms | 1,656 B | 404 B |
| Flash free space | 44.6 ms | 253.2 ms | 1,656 B | 114 B |
| Name filter | 37.5 ms | 214.1 ms | 1,469 B | 201 B |
| Verified 69,300-byte file | 377.8 ms | 460.6 ms | 92,536 B | 69,300 B |

Run `make lan-bench` with Node 22 or newer, the existing flash sample present and the Wi-Fi display bridge closed. The test connects directly to Chonkster, verifies its certificate for both protocols, alternates the order after a warmup, and validates names, sizes, capacity and file contents. Each row uses seven measurements per interface. Body sizes exclude TLS, HTTP and framing overhead. Shoji includes the display actions and encodes file chunks as Base64. REST sends the file as raw bytes. The current HTTP server closes after each response. The persistent Shoji rows reuse one upgraded TLS socket. A future HTTP keep-alive comparison could isolate the value of connection reuse.

These measurements came from one shared LAN while a USB upload and a Git clone were active. Fresh-connection maxima exceeded one second on both paths. USB packet retries occurred during the run. Repeat under quiet conditions before treating the numbers as typical. The experiment cannot determine the cost of encryption alone.

## Verification

```bash
make check
make build
CARGO_TARGET_DIR=target/desktop cargo test --locked --no-default-features
# Optional live smoke test. Creates the note described above once.
CARGO_TARGET_DIR=target/desktop cargo test --locked --test notes -- --ignored
```

The headless tests cover the parser, virtual paths, command history, completion, note conflicts, unsaved-edit guard, sensor conversion and sample limits. Live checks included both mounted volumes, the note round trip, browser pairing, hardware diagnostics and the encrypted comparison. The screenshots show the native layouts. Hardware removal during a write and a power failure between FAT renames were not tested.
