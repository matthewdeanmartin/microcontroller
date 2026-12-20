# Household boards on one Windows desktop

[Program Manager and SRE Monitor](program-manager.md) arrived in sprints 18–24. Run `make manager` to choose from all four applications and save the desktop. The following three-window command is still available.

Run `make house` from `thumbos` in Git Bash. Windows opens three independent native windows. Use Alt+Tab or Windows Snap to arrange them. Each supports the [seven Shoji styles](styles.md) and keeps its own connection, selection and dialogs.

| Window | Source | Transport | Browser |
|---|---|---|---|
| File Manager | Chonkster P4, internal flash and SD | USB on COM4 or [encrypted Wi-Fi](wifi.md) | [Shoji Web on this PC](http://127.0.0.1:3111/) |
| Documents | Household remoteStorage S3, signed-in account | Direct HTTPS over the LAN | [Angular manager on the board](https://remotestorage.local) |
| [HouseMetrics](metrics.md) | ESP32-S2 Mini, live counters | Read-only HTTPS over the LAN | [Angular dashboard](https://housemetrics.local) |

To open just one, use `make board` or `make storage`. **Ctrl+N** opens another window for the other app. The USB window needs the bridge running. Its original launcher owns that bridge. Closing the window that started a bridge stops that bridge. The S3 is independently powered and served. A phone can keep using Angular when every Shoji window is closed.

## Documents

![Windows sign-in for Household Documents](household-login.png)

1. If setup is required, use **Open manager** to create the household administrator. Shoji uses an existing account and never creates one. The native sign-in form stays the same across styles.
2. Sign in. **R:** is the account's document tree. Free space is the account quota minus live documents. Shared board space and revision history may limit writes sooner.
3. Double-click to browse or preview UTF-8 text. Use Import or drop a file. Set a relative path such as `notes/today.txt` to create the parent folders implicitly. Imports refuse collisions. Use private paths for personal files. Existing remoteStorage grants and publication rules still apply.
4. Use Export to save to a new file on Windows. Delete requires confirmation and the selected document's revision. A concurrent edit makes the request fail. Use the manager for revision recovery, publishing, grants and administration.
5. Use **Sign out** in the account sidebar, Disk, Special or Drive menu to revoke the session. Closing a window discards the in-memory cookie, but does not explicitly revoke its server record.

Commander can browse two directories of the same account. F5 imports, F6 exports and F8 deletes a document. There is no automatic transfer between accounts, boards or windows.

### Connection settings

`SHOJI_STORAGE` defaults to `https://remotestorage.local`. Credentials are accepted only over HTTPS or a numeric loopback HTTP origin for desktop tests. Shoji uses Windows trust plus the household public certificate from the sibling checkout. Set `SHOJI_CA` to a trusted PEM file on another laptop. No private keys belong on the client. With unreliable mDNS, use `SHOJI_RS_IP=192.168.1.168 make storage` after checking the current address. The hostname remains part of TLS validation. The override applies only to the native client.

## Sprints 11–16

| Sprint | Delivered | Verification |
|---|---|---|
| 11 | Identify the two services and establish a baseline | 13 original board checks, P4 flash sample readback |
| 12 | Extract the [Shoji data model](../shoji-model/src/lib.rs) and add a paged directory view to the manager | Real HTTP smoke checks for account isolation, invalid paths and revisions |
| 13 | Native HTTPS worker, sign-in, sign-out, quota and document operations | `make documents-test` uses a temporary manager, two API surfaces and no household credentials |
| 14 | Independent Windows launchers and style-specific commands | `make check` exercises all seven layouts, password clearing and selection isolation |
| 15 | Refresh the local framework build and verify coexistence | Rust, restart, remoteStorage.js, Angular and P4 regression checks |
| 16 | Hardware rollout and performance comparison | See the [rollout notes](#rollout) and measurements below |

### Interface boundary

The S3 advertises `shoji: 1` on `GET /manage/status`. After manager login and CSRF negotiation, `GET /manage/shoji/v1?path=notes&filter=&page=0` returns a Shoji view of up to 64 immediate children. The server derives folders and quota from a consistent catalog snapshot. It sends no document bodies or app grants in that view. The existing manager document API streams the bytes and enforces write conditions. This keeps a single implementation of account checks, storage limits, history and conflicts. REST and Shoji share HTTPS and data. The P4 continues using Shoji over USB.

### What the measurements say

The isolated desktop test created 80 three-byte documents under one folder. The test timed 11 warm HTTP requests per route including JSON parsing. One local run produced the following results.

| Response | JSON bytes | Median |
|---|---:|---:|
| Manager summary, whole account and metadata | 11,485 | 20.42 ms |
| Shoji root, one folder | 843 | 20.41 ms |
| Shoji notes, 64 files | 8,678 | 20.65 ms |

These are different response shapes. The root transfers 93% fewer bytes. No material latency win appeared on loopback. The benchmark excludes Angular startup, painting, user input, Wi-Fi and TLS. Page through all 80 and the two Shoji pages incur another request. The manager can reuse a summary for local navigation. Test equivalent user journeys on the board before choosing a default for another app.

## Roadmap after sprint 16

The [current roadmap](program-manager.md#next-steps) supersedes this earlier ordering.

1. **HouseMetrics read-only dashboard.** [Sprint 17](metrics.md) delivered a chart, counter table, freshness indicators, bounded polling and first timing comparison. A matched input-to-screen benchmark remains open.
2. **Application launcher and connection recovery.** Replace the two fixed launch choices with saved endpoints, capabilities and per-device identity. Verify disconnects during transfers and a board reboot. Keep the ability to launch one window directly.
3. **P4 storage and jobs.** Confirm the actual SD socket and wiring, keep internal flash as a fallback, then run a resumable import or download while all displays are closed. Reconnect to see status and results. This preserves the original unattended storage milestone.
4. **Mastobots administration.** Start with a read-only queue and error detail. Add privileged changes only with scoped authorization, explicit confirmation and audit records. Reuse proven forms and tables.
5. **Selective expansion.** Keep Angular and REST for phones, occasional use and complex apps such as NanaCoin. Reconsider WebDAV when a real drive-mapping workflow needs it. Additional historical styles and a custom internal window manager can wait.

## Rollout

On December 19, 2026 the S3 on COM25 matched the remoteStorage board identity. The existing project references the local miniframework checkout directly. Rebuilding with that checkout and Shoji produced build `20261219185709`, 2,413,008 bytes in the 3 MiB application slot. Both data backup checksums and the flash write verified. After reboot, the store reported zero accounts and zero documents. All 15 live board checks passed, including Shoji advertisement and HTTP 401 on anonymous access.

The Windows display passed 17 default tests and both separate integration tests. The native HTTPS probe passed using the hostname. The P4 returned its 69,300-byte sample intact, and the simulator browser workflow passed. The two native windows ran at the same time, one connected to the USB bridge and the other to the S3 on port 443. The bridge now discards a failed serial handle and requires a new handshake before accepting work on a replacement connection. A physical hot-unplug during a transfer remains untested.

For repeatable checks run `make check` and `make documents-test` from thumbos. For the read-only native TLS probe use `CARGO_TARGET_DIR=target/desktop cargo test --locked --bin shoji-server storage_probe -- --ignored --nocapture`. Run `make board-check` from remoteStorage for the five-host board suite.

The household board keeps its administrator setup in Angular. An authenticated hardware write test requires a real account. The temporary desktop fixture exercises that path without changing household data.
