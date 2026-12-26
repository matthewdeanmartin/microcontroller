# The simulator, Shoji Classic and Shoji Web

A tiny computer with big windows. Shoji Classic and Shoji Web draw the File Manager that runs on
Chonkster or in a separate simulator process on Windows. No board is needed for the simulator.

### Launch

From the repository root in Git Bash run

```bash
cd thumbos
make run       # simulator + classic, web at http://127.0.0.1:3110/
make board     # P4 on COM4 + classic, web at http://127.0.0.1:3111/
```

Choose either command, or run each in a different terminal. Open **Browser** for another display. If the matching backend is already running the new launcher uses it. Its original owner controls its lifetime. Use `make help` for the full list. See [P4 operations](p4.md) for the board build and update path.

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

![Shoji Web connected to the simulator](web.png)

Read the [design and feasibility study](../spec/design.md), [sprint log and tests](../spec/sprints.md), [wire contract](protocol.md), [browser comparison](browser.md) and [Chonkster probe](../spec/first-contact.md).
