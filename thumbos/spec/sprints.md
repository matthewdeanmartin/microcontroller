# Windows sprint record

See [sprint 74](../docs/board-served.md) for Party, well-known discovery, board-supplied screens, the generic viewer and live ESP32-S3 checks.

See [sprints 58–73](../docs/household-apps.md) for TownSquare, Bot Manager, Post Office, ten accessories, service compatibility tests and the [Chonkster deployment](../docs/p4.md).

See [sprints 48–57](../docs/fusuma.md) for Fusuma, the single-window desktop, all seven styles, app integration, keyboard shortcuts and offline checks.

See [sprints 39–47](../docs/sprints-39-47.md) for USB identification, Direct mode, persistent transfers, cleanup, HTTP reuse, account management, desktop restore, the Rust app SDK and P4 measurements. Sprint 38 awaits the PC SD adapter.

See [sprints 32–37](../docs/accessories.md) for the mini apps, Git Bash CLI, command window and encrypted comparison.

See [sprints 30–31](../docs/devices.md) for Trusted Devices, browser pairing and Transfer Manager.

See [sprints 28–29](../docs/wifi.md) for streaming stress tests, direct Wi-Fi File Manager, per-volume REST access and encrypted Shoji.

See [sprints 25–27](../docs/storage.md) for verified copies, the REST API and hardware measurements.

See [Media Player](../docs/media.md) for the Wi-Fi streaming side project, including the P4 HTTPS routes and resumable SD sync.

See [sprints 18–24](../docs/program-manager.md) for SRE Monitor, Program Manager, household discovery, saved desktops and Chonkster SD storage.

See [Sprint 17](../docs/metrics.md) for HouseMetrics, S2 identification and the live Angular comparison.

Continue with [the household sprints](../docs/household.md) for real hardware, the second application, the performance comparison and revised roadmap.

The approved milestone is one Rust File Manager, an independent Shoji client and display server, simulated SSD controls and a browser alternative. These ten increments cover that desktop milestone. They are a record of implementation and checks, not ten scheduled calendar periods or ten commits.

| Sprint | Delivered | Evidence |
|---|---|---|
| 01 · Inventory | P4 identity and repo reuse assessment | [Probe record](../docs/hardware.md), no firmware changes |
| 02 · Desktop workspace | Cargo package, separate binaries, optional graphics dependencies | Default and simulator-only builds |
| 03 · Shoji/1 | Versioned JSON views, actions, input events, loopback WebSocket and origin checks | Live socket and origin tests |
| 04 · Simulated device | Persistent Windows directory, per-display sessions, shared drive state | Name validation, reconnect, multiple sessions |
| 05 · File Manager | Folder browsing, pagination, filter, preview, create, rename, copy, cut, paste, trash and restore | Filesystem and pagination tests in temporary directories |
| 06 · SSD management | Host free space, shared write protection, simulated mount/eject, background inventory | Policy tests, scan survives closing originating session |
| 07 · Transfers | Chunking, staged imports, no-clobber publication, native checksum, picker and drag/drop support | Empty, interrupted, corrupt, concurrent and multi-chunk tests |
| 08 · Shoji Classic | Rust egui/eframe display, keyboard F5, title controls, dialogs and native I/O worker | Windows [screenshot](../docs/classic.png), native transfer test, launch smoke test |
| 09 · Shoji Web | Second renderer served directly from the simulator, no Angular build or CDNs | [Desktop](../docs/web.png) and [mobile-width](../docs/phone.png) captures and Chromium workflow |
| 10 · Integration | PowerShell launcher, tests, protocol budget measurement, architecture and tradeoffs | Commands below and [browser analysis](../docs/browser.md) |

## Reproduce

From the thumbos directory on Windows with stable MSVC Rust and the C++ build tools installed, run

```powershell
$env:CARGO_TARGET_DIR = 'target/desktop'
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
cargo build --locked
.\run.ps1 -NoBuild
```

There are ten shared integration tests plus one native worker test. Simulator-only mode runs the ten shared tests. The application needs no Node installation. For the optional browser test point NODE_PATH at a node_modules directory containing playwright-core with matching Chromium installed, then run `node tests/browser.cjs` after the build. Set SHOJI_CAPTURE to 1 with a .local directory present to save the web screenshots. The test starts its own device on an ephemeral port and removes only its own temporary fixture. It checks preview, creation, navigation, a byte-identical 123,456-byte upload and export, write protection, eject/mount and a 390-pixel viewport. The native worker test separately round-trips 147,483 bytes through a live socket and checks name collisions.

To capture Classic via eframe on this machine, close any running copy first. In a separate PowerShell session run

```powershell
$env:CARGO_TARGET_DIR = 'target/desktop'
New-Item -ItemType Directory -Force .local | Out-Null
cargo build --locked --features eframe/__screenshot
$env:EFRAME_SCREENSHOT_TO = "$PWD\.local\classic.png"
.\run.ps1 -NoBuild -Port 13111 -DriveHome "$PWD\.local\visual"
Remove-Item Env:EFRAME_SCREENSHOT_TO
cargo build --locked
```

The screenshot feature exits after the initial frames. Its timing can capture the connection screen on a slow machine. The screenshot verifies rendering, not every native input gesture. Native system file dialogs and Explorer drag/drop remain manual smoke checks.

## Original hardware gate after sprint 10

Verify the exact PCB and memory, preserve factory state, and profile a bounded embedded transport on the correct IDF revision. Keep the first live board demo read-only until card wiring and recovery are understood. The next architecture experiment is comparing Shoji and a resource API with equivalent workloads. Neither task requires discarding the existing framework.
