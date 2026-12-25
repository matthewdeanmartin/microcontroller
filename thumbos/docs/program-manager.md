# Shoji Program Manager and SRE Monitor

Sprints 18–24 · December 19, 2026

From Git Bash in `thumbos`, run `make manager`. Double-click a green application or choose **Open window**. Arrange the windows inside [Fusuma](fusuma.md) and choose **Save desktop** in Program Manager. Use `make native-manager` to arrange independent windows with Windows Snap. Next time, the launcher checks each saved device before opening its window. **Restore desktop** retries the saved set now. The startup checkbox adjusts one household application at a time. **Save desktop** now also records open **Accessories** launched by the manager. See [sprints 39–47](sprints-39-47.md) for details.

For an existing build, launch directly from the repository root in Git Bash.

```bash
./thumbos/fusuma
```

Keep `shoji-bridge.exe` alongside the desktop executable for File Manager. Close the directly launched build before recompiling it. The Make launcher for Program Manager and the accessories now uses the same stable executable location.

**Windows launcher regression check.** Start `./thumbos/fusuma --native` from Git Bash in a console. Open Settings from Accessories, then File Manager from the household list. Verify both windows appear and the bridge connects. Windows can return error 50 when a GUI process tries to pass Git Bash console handles to its children. Window and bridge launches now supply null standard streams. Hiding the bridge console alone did not resolve the problem. A direct PowerShell launch did not reproduce it.

![Four household applications found by Program Manager](manager.png)

| Application | Direct command | What runs where |
|---|---|---|
| File Manager | `make board` | Rust app on the P4, Windows USB bridge, native display or local browser |
| Documents | `make storage` | Account and document store on the S3, Shoji views over HTTPS |
| HouseMetrics | `make metrics` | Sensor records on the S2, REST queries and native charts |
| SRE Monitor | `make sre` | SRE bot on the S3, authenticated REST reads and native dashboard |
| [Bot Manager](household-apps.md) | `make bots` | Same S3, searchable roster and reviewed settings changes |
| [TownSquare](household-apps.md) | `make town` | Mastomini timelines, posting and notifications |
| [Post Office](household-apps.md) | `make mail` | Home Mail folders, messages, drafts and attachments |

The original `make house` still opens the first three. The native launcher and native SRE Monitor use the classic graphical style. In Fusuma they follow the desktop style. No terminal emulator is required.

## 18 · SRE session

Use the existing Mastomini Bots operator password. The network thread submits it once to `POST /api/v1/login` and holds the bearer token in memory. The UI clears the input when submitting. A rejected password or rate limit requires manual retry. Session rejection clears the displayed data. **Sign out** requests server revocation at `POST /api/v1/logout`. Closing the window also attempts logout within a bounded wait. Abrupt process termination cannot guarantee revocation.

![SRE Monitor sign-in dialog](sre.png)

Production connections use the HTTPS hostname and household CA. The client disables redirects and proxies. Use `SHOJI_CA` for a different certificate file. Direct SRE and tracker overrides are `SHOJI_SRE`, `SHOJI_SRE_IP`, `SHOJI_TRACKER` and `SHOJI_TRACKER_IP`. An IP override retains the HTTPS hostname. Plain HTTP is restricted to numeric loopback test fixtures.

## 19 · Fleet, findings and history

**Refresh** reads the bot's previous observations via `GET /api/v1/bots/sre/overview`, `history` and `actions` under the same prefix. It never starts a new fleet probe. The retrieval time belongs to the Windows display. A failed refresh leaves the last complete snapshot visible with the error and previous timestamp.

Select a host in **Fleet** for boot and reset history, free heap, largest block and Wi-Fi signal alongside usual readings. **Findings** shows triggered rules, suggested responses and observations. **History** matches each daily status character to the corresponding host, with UTC dates and recent events. Missing observations are distinct from failures.

## 20 · Pending actions and issues

**Pending** shows the board, requested action, evidence, stage and time window. The native data model omits approval codes. Open [the web console](https://mastomini-bots.local/app/sre) for approvals, cancellations and configuration.

**Issues** loads up to 50 open issues tagged `sre` on demand. It uses a separate unauthenticated HTTPS client for [the tracker API](https://ops-api.local/api/v1/issues?state=open&label=sre&limit=50). Links use numeric issue IDs on [Ops](https://ops.local/issues). Tracker downtime does not prevent viewing the fleet. SRE and Program Manager share the console frame, list selection, status strip and detail controls in `admin.rs`.

## 21–22 · Registry, discovery and device identity

The registry has four Windows application types. **Discover** checks the Chonkster CH343 USB identity and listens for `_https._tcp.local.` advertisements carrying the miniframework discovery marker. It also resolves saved hosts when multicast is unavailable. It never walks the subnet. Windows checks each supported HTTPS service through `/api/v1/sys`. A different app or MAC blocks launch for a remembered connection. TLS authenticates the service. The MAC helps detect swapped hardware. USB recognition uses the adapter serial and the File Manager handshake.

**Add connection** accepts a bare HTTPS origin for one of the network adapters. **Remember connection** saves an advertised instance. **Forget connection** removes the saved profile. A service that continues advertising can appear again as a candidate. A board replacement requires checking the identity and adding the replacement. Discovery is a snapshot. Run it again after a device moves or comes back online.

## 23 · Independent windows

One launcher starts separate instances of the same Rust executable. A per-profile file lock suppresses duplicates across launchers. Closing an application leaves the others running. A File Manager started by Program Manager owns its USB bridge unless one is already listening. The [local browser](http://127.0.0.1:3111/) needs that bridge to stay open.

The launcher stores application type, origin, MAC, last IP and startup preference in `%LOCALAPPDATA%\thumbOS\household.json`. Each profile has a separate window placement file. `SHOJI_HOME` selects a separate directory for tests. Credentials, current folders and active transfers are excluded. Sign in again in a new session. **Save desktop** records running registered profiles, so remember newly discovered connections before saving.

## 24 · Chonkster storage

File Manager starts on **S:**, the internal flash volume. Select **SD card (D:)** under drive management, Disk, Special, or the DOS Drive menu. **Internal flash (S:)** switches back. Each display has its own selection. Drive policy, usage scans and eject state apply across displays on that volume.

![The real P4 SD card in Shoji Web](p4-sd.png)

The card has 62,530,912,256 usable bytes, about 58.2 GiB. The card's managed workspace is `/thumbos/Files`, `/thumbos/Trash` and `/thumbos/Staging`. The space meter covers the volume. The usage scan counts managed files and trash. Other card directories remain outside File Manager. A failed mount leaves flash available. No automatic formatting occurs.

Use **Eject SD card** and wait for the safe removal message before removing it. The board remembers ejection across restarts. Select SD over USB to mount it again. Switching back to flash alone leaves the card mounted. An active transfer or usage scan blocks eject. Other displays retain offline handles until they explicitly reconnect to the card. Remounting starts a new volume session, including a fresh write policy. Switching volumes clears the clipboard and Commander panes. [Copy to S: or D:](storage.md) sends a selected file to the other volume and verifies its contents.

[Deployment receipt and build notes](p4.md)

## Verification

* `make check` passed formatting, Clippy and 25 default Rust tests. `make documents-test` exercised a temporary remoteStorage account. The live registry, Documents, HouseMetrics and SRE probes passed separately.
* SRE fixture tests covered sign-in, protected reads, expiry, rate limiting, logout, tracker isolation and rendering all five tabs at minimum window size. On the actual bot, all three anonymous requests returned HTTP 401. The public tracker returned zero open SRE issues. The live operator login remains untested. The bot needed no firmware update.
* A temporary desktop restored four application windows plus the launcher and USB bridge. Four placement files were written. A second launcher did not create duplicates. Discovery varied from about 4.5 to 18 seconds. One direct HouseMetrics cold request took 15 seconds. Warm requests through layout took 147–182 ms on that run.
* With a bridge running, `node tests/board.cjs --sd` reads both volumes. Adding `--write` creates the 41-byte SD sample if absent and tests transfer, busy eject, remount, stale sessions, protection and inventory. The 69,300-byte internal sample retained its checksum. The card was neither backed up nor formatted. Physical removal during a write remains untested.
* With Playwright available through `NODE_PATH`, `node tests/board-web.cjs` verified both volumes and five web styles on the P4. `node tests/browser.cjs` covered the simulator and mobile width.

## Sprints 25–27

The [storage report](storage.md) covers verified copies between flash and SD, the loopback file and volume REST API, timings against Shoji, and memory use during direct HTTPS streaming. [Shoji Media Player](media.md) runs directly on Chonkster over Wi-Fi. The USB bridge remains available for drive administration.

## Sprints 28–29

The [Wi-Fi report](wifi.md) covers interrupted reads, concurrent video playback, low-space handling, the encrypted Shoji link and direct per-volume browser access. Program Manager uses the existing USB adapter when present. Without the adapter it locates Chonkster over Wi-Fi.

## Sprints 30–31

[Trusted Devices and Transfer Manager](devices.md) add browser approval and revocation on Chonkster, along with a desktop upload queue. Their launcher buttons open independent utility windows. Neither the queue nor pending approvals go into the saved desktop.

## Sprints 32–37

The [Accessories guide](accessories.md) covers Notepad, System Monitor, Temperature, Settings, the Git Bash CLI and the native command window. A paired TLS comparison measured a median 36.9 ms for a listing on an existing Shoji session and 279.2 ms over the current HTTPS resource API.

## After sprint 47

1. Resume sprint 38 when the SD card is available in the PC adapter. Keep restricted and shared imports separate.
2. Measure a small sample on Chonkster-Direct with the client joined locally. Confirm board wiring before attempting native USB.
3. Keep CLI transfers distinct from the saved desktop queue until there is a common job owner. Check simultaneous household clients with short read-only requests.

Keep WebDAV on hold. Schedule unattended background jobs last. The SRE and HouseMetrics adapters demonstrate why a native interface can reuse existing REST services. Reserve a custom wire representation for cases where measurements or board constraints justify it.

## Household bot roadmap

The detailed plan lives in the sibling Mastomini checkout at `mastomini_bots/ROADMAP.md`. B1–B5 shipped on December 20. B6 is proposed. [See the client instructions](household-apps.md#household-bot-controls). Keep bot logic and state on the S3 and poll rules on Mastomini. Fusuma and the web app share the same board services.

| Sprint | First useful result |
| --- | --- |
| B1 | TownSquare exports a follower-authorized summary of SRE traffic. Bot Manager explains the cause of each post or skip. |
| B2 | SRE groups flapping boards into incidents and sends one planned daily report. |
| B3 | Shoebox waits for a vote. An empty seven-day poll reopens without advancing the story or using OpenRouter. |
| B4 | Preview four, six and eight aquarium residents and compare visible bubble trails on the same dates. |
| B5 | Use the offline replay harness and budgeted live comparison to evaluate an exact Qwen 35B variant and configured OpenRouter choices. |
| B6 | Prototype Pocket Naturalist, an on-demand explanation of a fish's last three moves. Nine more ideas follow in the bot plan. |
