# Does Shoji replace REST and Angular?

**Keep both options open.** Shoji transports an application's presentation model and events. REST exposes resources to many consumers. Angular is one possible renderer for either approach. They answer different questions.

Classic and Web are two actual display servers for one Rust application. Web uses a small dependency-free HTML/CSS/JavaScript adapter embedded in the simulator. The browser downloads it once per page load, opens the same socket as Classic and renders its own controls. Web has breadcrumbs, modification dates, keyboard-accessible rows, a responsive layout and file pickers. Classic has a retro shell, drive icons, local drag-and-drop and streaming export. Neither needs a second filesystem implementation.

![Web desktop](web.png)

[Phone-width rendering test](phone.png) uses a 390-pixel Chromium viewport on Windows. The service is loopback only. The screenshot does not imply a phone can connect across the LAN.

## A measured starting point

Run `cargo test --locked measure_snapshot_budget -- --nocapture` from thumbos. On this Windows run, with five-byte files named sample-000.txt and so on, payload lengths were as follows.

| Items | Complete Shoji JSON view | Rows alone | Additional view bytes |
|---:|---:|---:|---:|
| 0 | 1,234 | 2 | 1,232 |
| 4 | 1,525 | 293 | 1,232 |
| 64 | 5,906 | 4,673 | 1,233 |

These are application data bytes. Time stamps and disk statistics can alter lengths. The rows-only figure is a baseline, not a measured REST response. This excludes HTTP, WebSocket, TCP, TLS, the browser bundle, parsing and rendering. The snapshot repeats the action catalog and disk details. Caching the catalog and sending revisions or small changes is more promising than blindly switching codecs. A file chunk also incurs base64 expansion. Benchmark binary frames or a separate streaming HTTP path for bulk data.

The monorepo's [format measurements](../../miniframework/docs/FORMATS.md) put representative small-response encoding at about 0.01–1 ms compared with approximately one second for a full TLS handshake on earlier boards. These numbers motivate persistent connections and batching. They are not Chonkster measurements. [Existing streaming replies and requests](../../miniframework/crates/miniframework/src/site.rs) are a useful starting point for lower-memory file transfers. The current Shoji simulator implements its own loopback transport.

## A fair comparison on hardware

1. Use identical data and storage logic. Compare an Angular REST view using keep-alive, Web using Shoji and native Classic. Include cold and warm starts separately. Give both approaches equivalent TLS and access control.
2. Measure firmware and static asset sizes, network bytes, peak internal heap and PSRAM, largest free block, CPU time, first useful view, and median and p95 interaction latency. Test the same empty, 64-row and very large directories.
3. Repeat listing, scrolling, filtering, renaming, importing, exporting and recovering from disconnects. Include background SD reads while Wi-Fi is busy. Measure integrity and throughput for transfers independently of command latency.
4. Evaluate accessibility, offline installation, keyboard navigation, troubleshooting and cost of adding another app. Preserve a direct resource API for scripts and future WebDAV even if Shoji wins for UI reuse.

Shoji makes a stronger case when several shells need a common vocabulary, a device initiates frequent updates or a disconnected app keeps working. REST is attractive for ordinary resource access, independent clients and cacheable reads. A custom UI may still be easiest to develop in Angular. The prototype establishes feasibility for two renderers. There is no benchmark here establishing overall dominance.
