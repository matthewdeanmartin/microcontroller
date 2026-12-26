# thumbOS and Shoji | design and feasibility

December 2026 · Original design record and Windows prototype decisions

The holiday goal is to give a tiny independent computer the expansive desktop we wanted in 1993. A Windows machine lends its monitor, keyboard and mouse. No soldering, attached monitor or tiny touchscreen required. The board should eventually keep doing useful work when the laptop goes away. Storage gives us a reason to leave it powered on.

## Names

**thumbOS** names the operating environment. **Shoji** names the distributed window system, after shōji, the Japanese paper screens that form sliding partitions and windows. The paper-wall theme fits a windowing system in its own right. PaperWall, PaperPane, RicePaper, Origami and Fusuma were other candidates. **Chonkster** is the flagship hardware nickname. **Shoji Classic** is our first desktop. “Shoji 3.11 for Workgroups” remains a holiday joke.

The [original shared conversation](https://chatgpt.com/share/6b2693e4-00e4-83e8-ac3d-de3bac47eebf) began by asking how to stream a Windows 3.11-style interface over Wi-Fi. Its second turn asked whether the board needs to know what a widget looks like. That question determines the architecture.

## Display strategies

| Representation | Work on device | Traffic | Fit |
|---|---|---|---|
| Full frames or MJPEG/H.264 | Rasterize and often encode video | High for a static desktop | Reserve for moving pictures. Lossy compression can spoil small text. |
| VNC/RFB or custom dirty rectangles | Draw widgets locally, track changed pixels | Excellent when little changes, spikes during scrolling or window moves | Good adapter for an existing embedded GUI |
| Drawing instructions | Calculate drawing geometry, clipping and text positions | Low for lines, fills, glyphs and icons | Useful graphics canvas |
| Semantic views and events | Own logical state, commands and data | Low for most user actions, larger initial description | Primary Shoji model |

The first proposal in the chat is sound for firmware that already draws a screen. Use an LVGL virtual display, send dirty rectangles from its flush callback, keep the pointer local, and display on Canvas with nearest-neighbor scaling. Solid fills, indexed pixels and RLE fit broad flat areas. Consider LZ4 after profiling. At 640 × 480, a four-bit frame costs 150 KiB. At 30 full frames/s that means 36.864 Mbit/s before overhead. The same screen at eight bits costs 300 KiB and RGB565 costs 600 KiB. Hardware video support does little to help an idle file list.

At 800 × 600 a single framebuffer costs 234.4 KiB at four bits, 468.8 KiB at eight bits, 937.5 KiB at sixteen bits or 1.83 MiB at thirty-two bits. Two hundred hypothetical 64-byte widgets cost 12.5 KiB before strings, application data, allocator overhead and protocol buffers. This is an illustration, not a measured working set. Regenerate views from app state where possible. Avoid retaining an entire file catalog in RAM on a board.

## Why the screen machine is the server

In [X terminology](https://www.x.org/guide/concepts/), the display server offers input and display resources to applications. The machine opening the network socket need not have the same role. X11 offers low-level windows and drawing primitives. Shoji goes higher and can say “show these files and offer these actions.”

```text
Windows today, other display hosts later
  Shoji Server   Classic / Web / future shells
  local layout, fonts, pixels, keyboard, selection, cursor
               ↓ events                 ↑ views
             Shoji protocol over a persistent link
               ↓                        ↑
  Shoji Client   File Manager session and action catalog
  thumbOS        drive policy, storage, jobs, future app runtime
  Windows simulator today  |  ESP-IDF / FreeRTOS on the future device
```

The Windows native process dials the simulator. The simulator accepts connections as the network listener and serves the small Web display bootstrap page. It is the graphical client. File Manager lives inside that client. Each display has its own session. They share the same files and drive policy. A full desktop replacement, generic widget tree and arbitrary application loader are future work. [Shoji/1](../docs/protocol.md) is a deliberately small File Manager vocabulary.

Imagine a window containing a directory tree, a table with name, size and modification time, a toolbar and a status bar. The device offers actions and a page of rows. The server picks fonts, geometry, scrollbars, keyboard or touch controls, and native or custom drawing. Hover, window movement, cached scrolling, menu navigation and editing an unsubmitted field should stay local. Open, save, directory changes, application launches and job starts require the device. Ultimately stable row IDs and revision numbers should replace name-based commands for multi-user scenarios.

Provide three graphics layers as demand emerges. Ordinary applications use semantic controls. Custom charts, drawing tools and games get a canvas with fills, lines, blits and text. Photos or legacy apps can supply bitmap regions. These can eventually share a single window. The prototype implements the first layer for one app.

## Desktop families

Keep widgets (buttons, lists, trees, fields), window management (placement, focus, resizing, stacking, tiling) and shell (launcher, icons, notifications) separable. Switching shells should eventually preserve the running application. Today Classic and Web can connect at once. Changing displays starts a fresh view at the root.

* **Classic** uses a teal desktop, gray bevels, navy title, pixel-art icons and one virtual application window. Minimize and maximize inside one native window. Future delights include bitmap fonts, program groups, minimized icons, modal dialogs and an absurdly overqualified clock.
* **Modern** would use scalable controls and modern typography. Shoji Web already explores this design.
* **Tile** would serve keyboard-driven administration and simultaneous device monitors.
* **Terminal** could offer box-drawing menus and a Norton Commander or Turbo Pascal feel.
* **Web** runs in a browser without a native install. The first implementation is an embedded HTML/CSS/JavaScript display adapter for the same Rust client. See [comparison](../docs/browser.md).

A longer-term goal is one display connected to many boards at once. File Manager and Downloads might live on Chonkster, a temperature chart on HouseMetrics and a wallet or history on NanaCoin. Give each board a clear identity, independent permissions and a failure boundary. Existing miniframework apps could offer a Shoji interface alongside their web pages. No cross-board clipboard or file transfer without explicit user intent.

## Why an ESP32?

| Idea | Judgment |
|---|---|
| Novelty computer | High joy and ample capability. The retro desktop is reason enough. |
| Thumbdrive with compute | Highest practical priority. Make data portable, browsable and independently processable. |
| Personal hosting | Useful for small household sites, feeds and apps with modest traffic. Uptime, backups, bandwidth and maintenance matter when comparing to paid hosting. |
| Background jobs | Strong fit. A powered board can finish downloads, indexing or feed collection after the display disconnects. |
| Travel workspace | Useful where permitted. Access from a managed laptop can expose data via display, logs, clipboard, downloads or monitoring. It cannot guarantee separation from that machine. |
| Secrets | Separate threat model, provisioning, key protection, access control, recovery and update strategy required. Keep real credentials out of this demo. |
| Sensors and factory gadgets | Natural future apps for the same shell. No extra wiring for the initial project. |
| General NAS | Expect modest concurrency and bandwidth. Avoid depending on one card for irreplaceable data. |

## Storage comes first

Build one storage service shared by File Manager, jobs and eventual HTTP/WebDAV consumers. Map microSD to user files, internal flash to firmware/configuration and PSRAM to working memory or a transient RAM disk. Expose named volumes. Prefer straightforward streaming HTTP and later WebDAV for interoperability. Defer SMB until measured use cases warrant that work.

The first issue on hardware is simultaneous SD and network traffic. Measure both directions, round-trip time, power interruptions, card removal, bounded buffers and internal heap for drivers. The existing P4 profile shares the SDMMC controller across two slots. Test this exact board before carrying over its pin assumptions. [Espressif's filesystem guidance](https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-guides/file-system-considerations.html) describes FAT's power-loss limitations. Stage writes, verify length, flush before publication, recover interrupted uploads, provide safe ejection and never auto-format a card on mount failure. A desktop temporary-file test cannot prove power-loss durability on FAT.

The current simulator offers Files, Trash and Staging on a single persistent directory-backed SSD. It has no physical volume operations, formatting or permanent erase. Scan counts logical file lengths including trash. Write protection and mount state belong to the running simulator. The prototype cannot measure real SSD health, TRIM, microSD performance or wear.

## Runtime and applications

Use Rust for application logic, protocol and the native renderer. Lean on ESP-IDF and FreeRTOS for the future hardware layer. Avoid paying for an embedded toolchain during normal desktop iteration. The [existing framework](../../miniframework/README.md) already demonstrates desktop equivalents, bounded servers, provisioning, TLS, sessions and background work. Keep board-specific bindings and configuration outside desktop builds. The current package separates modules and binary targets. Extract reusable crates for protocol, client, renderer, storage and runtime once another app actually needs them.

Start with statically linked Rust applications. A possible future contract is shown below.

```rust
trait Application {
    fn name(&self) -> &str;
    fn launch(&mut self, ctx: &mut AppContext);
    fn event(&mut self, event: UiEvent, ctx: &mut AppContext);
    fn suspend(&mut self, ctx: &mut AppContext);
    fn close(&mut self, ctx: &mut AppContext);
}
```

A UI builder could declare a File menu, New Folder, Upload and Exit commands, a files table and Ready status. A shared event loop and small bounded worker pool would avoid a FreeRTOS stack per window. Compiled apps share a failure domain. Firmware rebuilds are the tradeoff for efficient type-safe code. Lua might later offer easy installable scripts. WebAssembly might offer portable packages and isolation if its runtime fits. Custom bytecode would mean supporting our own language. Resist that holiday rabbit hole until we have measurements.

**First wave.** File Manager is the only commissioned application for sprints 1–10. Drive management lives inside it. Future candidates are Notepad, a transfer manager, CPU/heap/network system monitor, Control Panel, Program Manager and Clock. A terminal, network settings and GPIO controls can follow when they have a device to manage.

**Second wave.** A drag-and-drop inbox, independent URL downloader, searchable index, duplicate finder, file-based personal wiki, photo gallery, archive utility, scheduled backup receiver and offline RSS reader all exercise useful storage and background services. Classic already accepts one dropped file.

## Roadmap and success criterion

**December 2026 update.** The following is the original sequence. The P4 now runs the USB application with flash storage. The S3 serves both Angular and a Shoji Documents endpoint. Follow the [revised roadmap](../docs/household.md#revised-roadmap) for the next milestones.

The original sequence was identify hardware, build a Windows simulator and renderer, prove remote widgets and reconnect, run on hardware, add SD-backed files, run independent jobs, prove another window system, then add WebDAV and measure performance. The desktop-first request moved simulated storage and a second display ahead of flashing. The [ten-sprint record](sprints.md) distinguishes delivered work from these goals.

The eventual demonstration starts with a board powered from USB. Discover chonkster.local, connect, open the retro File Manager, drag a file onto the card and start a job. Close the display, reconnect later and see the completed job. Change the desktop while the same applications keep running. Today two Windows processes and a browser demonstrate the interaction and a background inventory. Discovery, portable session restoration, physical media, Wi-Fi and embedded deployment remain separate milestones.
