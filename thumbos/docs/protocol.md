# Shoji/1 | Windows wire contract

The [household HTTPS adapter](household.md#interface-boundary) uses the same view and action types. A row can also carry an opaque document revision for conditional operations. The USB firmware omits that field.

The display server starts a connection to the simulated device at `ws://127.0.0.1:3110/shoji/v1`. HTTP GET on `/` serves the Web renderer. The address and Host must match. A browser Origin must match the local HTTP origin. Connections without Origin are allowed for the native client. This is a trusted local development endpoint. A process on this computer can act as a display. Do not expose it through a proxy or port forward.

Each text frame carries one JSON event or one reply. Send one event, wait for the reply, then send the next. Ping and close use WebSocket control frames. The simulator caps incoming frames and messages at 96 KiB. It times out transfer inactivity after 30 seconds and ordinary inactivity after ten minutes. Classic refreshes after a minute of inactivity. Displays reconnect at the root with fresh navigation and clipboard state. Files, the mounted flag, write protection and the latest scan are shared in the simulator. Only files and trash persist after the simulator stops.

## Views and events

```json
{"op":"hello"}
```

The response is a `view` with version 1, title, breadcrumbs, path, rows, actions, page index, total filtered count, filter, disk, trash flag, clipboard label and status. Each row supplies name, folder flag, byte count and modified time in Unix seconds. Each action declares an operation, group, label, input mode and enabled state. Inputs are empty, name, item, file, upload, confirm or rename. Controls are advisory. The app validates operations itself. See [wire types](../shoji-model/src/lib.rs) and [File Manager](../src/app.rs).

| Operation | Event fields | Result |
|---|---|---|
| hello, refresh | none | Full view |
| root, bin | none | Files root or trash |
| open | name | Directory view or UTF-8 preview capped at 8 KiB |
| ancestor | size = number of directory components to retain | Parent view |
| search | value = substring, empty to reset | Case-insensitive folder filter |
| prev, next | none | Up to 64 rows ordered folders first |
| mkdir | value = new name | Create folder |
| rename | name, value = new name | Rename without intentional overwrite |
| copy, cut, paste | name on copy or cut | Per-session clipboard, paste into current directory |
| trash, restore | name | Move to flat trash or restore to SSD root |
| protect | none | Toggle simulator write protection |
| scan | none | Start inventory, refresh for result |
| eject, mount | none | Change simulated availability |

Names are single components. Windows device names, paths, alternate streams, links and reparse points are disallowed. Ordinary file copy, folder move and folder rename are supported. Recursive copy, hard-link isolation, OS-level sandboxing and protection from hostile concurrent host-side filesystem changes are outside this prototype. Use a fresh dedicated folder. Copy holds the shared lock while copying. The display can remain responsive while another filesystem operation waits.

## Byte transfer

* Import starts with `{"op":"upload","name":"hello.txt","size":3}`. An ack reports offset 0. Send `{"op":"write","size":0,"value":"YWJj"}` for the bytes abc. Size on write means the expected offset. Each ack reports the new offset. Raw chunks are at most 49,152 bytes.
* Send `{"op":"finish"}` to verify length, sync and publish without overwriting another file. An optional value supplies lowercase SHA-256 hex. Classic provides it. Web checks length through the device. Refresh after the final ack.
* Export starts with download and name. The initial ack contains the total byte length in offset. Repeated read events yield chunk replies with base64 data, cumulative offset and done. Read once even for an empty file. Native export stages to a temporary file beside the chosen destination. Web assembles a Blob and limits exports to 64 MiB.
* Cancel drops the pending transfer. An out-of-order event, invalid data, timeout or normal disconnect drops the staging handle. Eject and protection changes are blocked during transfers or scans. Process termination or power failure can leave staging files behind. Never assume the absence of a final acknowledgement proves a write failed. Refresh before retrying.
* Errors carry type error and a human-readable message. Raw filesystem errors can include local details. A future LAN version needs authenticated pairing, TLS, resource limits, sanitized errors, explicit policy-setting commands, revision checks, stable object identities and recovery semantics.

This first vocabulary is File Manager specific. The simulator sends whole snapshots. A future general toolkit could use create-window, child widgets, stable IDs, patches, capability negotiation, a canvas and bitmap tiles. Before moving to slower links, measure a binary or separate HTTP file channel, smaller chunks, concurrent transfers and bounded queues.
