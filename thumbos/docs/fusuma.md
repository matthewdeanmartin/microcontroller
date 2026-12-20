# Fusuma · The thumbOS desktop

One native window contains the Shoji desktop. Fusuma handles moving, resizing, stacking, tiling and switching applications inside it. A File Manager on Chonkster can overlap HouseMetrics from a different board or a local Notepad window.

![HouseMetrics receiving live data in a window above Program Manager](fusuma.png)

## Launch the built desktop

From Git Bash at the repository root, run one of these commands.

```bash
./thumbos/fusuma
./thumbos/fusuma --native
```

The first opens Fusuma. The second keeps the original multi-window launcher for separate monitors or debugging. Both use the existing build. The equivalent executable flags are `--desktop` (also `--manager`) and `--native-manager` on `thumbos/target/desktop/debug/shoji-server.exe`. Keep `shoji-bridge.exe` next to it. Run `make build` inside `thumbos` for a new checkout. The Make commands `make desktop`, `make manager` and `make native-manager` build before launching.

The Make launcher for the desktop and accessories now uses a stable executable location. Close those windows before rebuilding if the Windows loader has locked a binary. Discovery and the local bridge can still trigger Windows network permission prompts. The launcher makes no firewall changes.

## First five minutes

1. Open **Program Manager**. Green rows represent available devices. Double-click one or select **Open window**. **Discover** retries connection checks. The desktop shortcuts and the program menu also open the first available matching device. Use Program Manager to choose between two devices offering the same app.
2. Double-click **Notepad** on the desktop or use the program menu at the lower left. Drag its title bar over the other window. Drag a right or bottom edge or use the lower-right grip to resize. Double-click the title bar to maximize or restore.
3. Press **Ctrl+1** to tile the windows. Press **Ctrl+4** to get the Windows 95 desktop back. **F11** toggles fullscreen. Select a task or minimized icon to restore it. Closing Program Manager minimizes it so the registry stays available.
4. Choose **Save desktop** in Program Manager. On startup, saved accessories reopen locally. Household apps wait for discovery and identity checks. **Restore desktop** reapplies the layout and retries the saved set without closing unrelated work. Saving a layout never saves a note's contents or starts a transfer.
5. To return to an older desktop, use the style selector at bottom right or **Settings → Desktop style → Apply**. Other accessory preferences take effect when opening new windows.

| Shortcut | Action |
|---|---|
| Ctrl+1 through Ctrl+4 | Windows 1, 2, 3.11, 95 |
| Ctrl+5 through Ctrl+7 | COW, Turbo Vision, Commander |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous application |
| Ctrl+F1 / Ctrl+F2 | Minimize / toggle maximize |
| Ctrl+F3 / Ctrl+F4 | Show desktop / close focused app |
| Ctrl+F5 / Ctrl+F6 | Tile / cascade |
| F9 in DOS styles | Style menu |
| F10 | Program menu. Use arrows, Enter and Escape |
| F11 | Toggle fullscreen |
| Ctrl+N / Ctrl+M in File Manager | Switch to Documents / HouseMetrics |

Windows keeps its own Alt+Tab and Alt+F4. Inside Fusuma the native close request goes to all apps. Notepad can veto a close over unsaved changes. An active Transfer Manager requests a pause. Confirm or finish the operation and try closing again. File pickers and web pages, including Media Player, still open through Windows.

![Windows 1 tiling with live HouseMetrics and Program Manager](fusuma-tiles.png)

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

![Turbo Vision desktop with settings and keyboard menu, captured offline](fusuma-turbo.png)

## Implementation notes

* [Fusuma](../src/bin/shoji-server/manager/fusuma.rs) owns the applications, layout, shortcuts and focus. A small message queue lets Program Manager and app links open registered apps inside the desktop. Saved strings never become arbitrary executable names. Reopening an app raises its window.
* [Surface](../src/bin/shoji-server/manager/fusuma/surface.rs) translates input into app-local coordinates. Each app uses its own widget IDs, modal stack and font textures. The host translates the resulting meshes into desktop coordinates, remaps texture IDs, clips each app to its client area and releases textures when the app closes. A small pane scales its logical canvas to keep commands reachable. Maximize it if text gets too small.
* [Desktop styling](../src/bin/shoji-server/manager/fusuma/chrome.rs) handles frames, controls and menus. Windows 1 stays tiled until another style is selected. Earlier Windows styles show minimized icons. The DOS styles share keyboard access and use specialized text layouts in File Manager, Documents and HouseMetrics. The accessory forms retain their rich controls and use DOS colors and type. They remain graphical applications and do not require a terminal or a separate 80×25 implementation.
* Files are still served by the original board or service. A hidden process provides the loopback bridge for Chonkster. A saved network app carries its own verified origin and address into its worker, so launching another app does not mutate global connection variables. No firmware changes are required.
* Apps share a process. Isolated widget state does not provide process security or guarantee crash containment. Fusuma catches ordinary Rust panics during app updates. A fatal process failure still affects the desktop. Native mode remains available for independent windows.
* `%LOCALAPPDATA%\thumbOS\household.json` records profiles and requested apps. `fusuma.json` records their local rectangles, order, active window, tiling and minimized/maximized flags. `shoji-style.txt` holds the selected style. `SHOJI_HOME` chooses an isolated profile and `SHOJI_THEME` overrides startup style. Transfer paths remain in the [separate queue](devices.md).
* To add a tool, register its Rust module in [the SDK](../src/sdk.rs) as described in [sprint 46](sprints-39-47.md). It inherits the program menu, window lifecycle, action buttons and style changes through the same host. No new process entry point is needed.

## Verification

The live Git Bash check used a separate profile with the four household connections and four accessories requested. Windows reported a single responding Fusuma application and a responding background bridge. The first two screenshots above are from the live desktop. They predate the last input and menu refinements. The SD card stayed ejected and no library transfers ran.

For the desktop-only checks, run these commands from `thumbos`.

```bash
CARGO_TARGET_DIR=target/desktop cargo test --locked --offline --bin shoji-server fusuma
make desktop-screens
```

The [input tests](../src/bin/shoji-server/manager/fusuma/tests.rs) cover focus, clipping, menu click isolation, scaling, text editing, close veto, placement, restoration, app reuse and keyboard commands at two desktop sizes. The [screenshot script](../tests/desktop.sh) creates an isolated profile, suppresses network discovery and opens only local Settings and the menu. It verifies that all seven images exist and differ, then restores the standard build. Visual review still matters for clipping and color changes. The screenshots are not an exhaustive app-by-theme matrix.
