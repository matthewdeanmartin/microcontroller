# thumbOS

**[Party and board-served Shoji UI · Sprint 74](docs/board-served.md)**

Run `./thumbos/fusuma` and choose **F10 → Party** or **F10 → TownSquare**. The ESP32 supplies the screens. Open **Endpoints** to inspect its catalogue or **Health** to check the board. TownSquare also offers **Full desktop** for its richer REST client.

**[Household apps · Sprints 58–73](docs/household-apps.md)**

Start the built desktop with `./thumbos/fusuma` from the repository root. Press **F10** for **Bot Manager**, **TownSquare**, **Post Office** and ten new accessories. The guide includes screenshots, sign-in instructions, hardware checks and limits.

**[Fusuma desktop · Sprints 48–57](docs/fusuma.md)**

In Git Bash, use `./thumbos/fusuma --native` for independent native windows. To build from source, run `make manager` inside `thumbos`. Press **F10** for the program menu, **Ctrl+1** to tile, **Ctrl+4** for Windows 95 or **F11** for fullscreen.

![Fusuma running live HouseMetrics alongside Program Manager](docs/fusuma.png)

**[Sprints 39–47](docs/sprints-39-47.md)** · Launch `make manager` from Git Bash, then try **Accessories → Drive Inspector** or **Storage Cleanup**. Save the desktop to reopen accessories. Transfer Manager restores its queue paused or waiting for manual start. The board remembers SD ejection across reboots. Use `make usb-info` to identify the cable or `make direct-status` to check the radio via USB.

Open **Accessories** in `make manager` for [Notepad, System Monitor, Temperature, Settings and Command Window](docs/accessories.md). In Git Bash, run `./shoji help` from `thumbos` for the same file and device commands. The [encrypted comparison](docs/accessories.md#37--encrypted-shoji-versus-direct-rest) measures persistent Shoji and direct HTTPS against the same P4.

**[Chonkster over Wi-Fi](docs/wifi.md)** — Use `make wifi` for Shoji Classic, or open [File Manager on the board](https://chonkster.local:8443/api/v1/) with the private CA and a file account. The website and REST service work while your Windows PC is off.

**[Storage and REST](docs/storage.md)** – Copy files between S: and D: on Chonkster or use the USB bridge’s loopback REST API. Run `make bridge` and try `curl http://127.0.0.1:3111/api/v1/flash`.

**[Media Player](docs/media.md)** streams videos from Chonkster’s SD card over Wi-Fi. Run `make media-sync` for the restricted matt library and `make media` to watch. Use `make media-sync-public` only for files you put under `C:\github\NAS_MEDIA\Public`. You can also select File Manager in Program Manager and click **Media Player**.

**Start with `make manager` in Git Bash.** [Program Manager](docs/program-manager.md) finds Chonkster, remoteStorage, HouseMetrics, Mastomini, Mastomini Bots and Home Mail. Double-click an application to open it inside Fusuma. Arrange the windows and choose **Save desktop** to reopen that set next time.

Open **Transfers** or **Trusted Devices** from the launcher. The [pairing and transfer guide](docs/devices.md) covers how to approve a phone, revoke a browser, move files and resume partial video uploads. Both tools also launch directly with `make devices` and `make transfers`.

![Program Manager on the household network](docs/manager.png)

`make sre` opens the read-only SRE Monitor directly. `make house` still opens the original three windows. See [household setup](docs/household.md) and [HouseMetrics](docs/metrics.md).

A tiny computer with big windows. **Shoji Classic** and **Shoji Web** render the Rust File Manager running on Chonkster (ESP32-P4) or in a separate simulator process on Windows.

![Shoji File Manager in the 3.11 style](docs/style-3.11.png)

In Classic, **Ctrl+1** through **Ctrl+4** select the [four Windows styles](docs/styles.md). Open **DOS** or use **Ctrl+5**, **Ctrl+6** and **Ctrl+7** for [COW, Turbo and Commander](docs/dos.md). Try **F1** for help and **Grid** for display density. Shoji Web has its own Style dropdown.

### Launch

From the repository root in Git Bash run

```bash
cd thumbos
make run       # simulator + classic, web at http://127.0.0.1:3110/
make board     # P4 on COM4 + classic, web at http://127.0.0.1:3111/
```

Choose either command, or run each in a different terminal. Open **Browser** for another display. If the matching backend is already running the new launcher uses it. Its original owner controls its lifetime. Use `make help` for the full list. See [P4 operations](docs/p4.md) for the board build and update path.

Use stable Rust for Windows with the MSVC toolchain and Visual Studio C++ build tools. In PowerShell at the monorepo root run

```powershell
.\thumbos\run.ps1
```

The launcher builds both executables and starts the simulator. Closing Classic stops the launcher’s simulator too. Click **Browser** for a second display at [127.0.0.1:3110](http://127.0.0.1:3110/). Use the numerical address. Other Host headers are intentionally rejected.

For a standalone browser session use `./thumbos/run.ps1 -BrowserOnly` and open the printed URL. This build skips egui and the native dialogs. Use `-Port 3111` to change ports or `-DriveHome C:\path\to\a\new\demo-folder` to choose a separate simulation. Use one simulator per folder.

### Take a tour

1. Double-click Welcome.txt. Drop one Windows file into Classic or choose Import. Double-click folders to navigate. Use Up in Classic or the breadcrumbs in Web.
2. Select a file and Copy or Cut. Open Documents and Paste. Cut also moves folders. Export to a new name. Open previews UTF-8 text up to 8 KiB.
3. Move a file to Trash. Select Trash, the item, then Restore to root. A name conflict leaves both files untouched. There is no permanent delete command.
4. Choose Scan usage to inventory the simulated SSD. Try Write protect, Eject SSD, Mount SSD and Allow writes. These controls affect every display. Refresh the other display for a new snapshot.
5. For a disconnect experiment launch the processes independently in separate terminals from this directory. Run `cargo run --locked --bin thumbos-sim` and `cargo run --locked --bin shoji-server`. Close and reopen just the display. Files persist and the simulator continues running.

**Storage boundary.** In the simulator S: labels `.local/chonkster/Files` under this project. Trash and Staging are sibling folders. There is no Windows drive mapping or physical disk management. The simulator's free-space meter reports the underlying Windows volume. On Chonkster, files use a separate wear-levelled internal flash partition. Use disposable copies. Any local process with access to the loopback port can issue commands. On the LAN, file and media services require separate credentials and use TLS. The desktop relay remains local to this PC.

![Shoji Web connected to the simulator](docs/web.png)

Read the [design and feasibility study](docs/design.md), [sprint log and tests](docs/sprints.md), [wire contract](docs/protocol.md), [browser comparison](docs/browser.md) and [Chonkster probe](docs/hardware.md).
