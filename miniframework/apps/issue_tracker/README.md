# issue_tracker

A generic household issue tracker on miniframework, for `ops-api.local`. Anything
can file issues: the SRE bot, a board reporting its own bugs, a script, a person.
Nothing in it is SRE-specific.

Deployed on the ESP32-S3 N16R8 DevKitC-1 (`a4:cb:8f:d5:21:88`), migrated
from the Waveshare screen board on October 31 with issues and tokens intact.
See DEPLOY.md for backups, verification and the current deployment procedure.

The headless N16R8 firmware enables the GPIO48 WS2812 status LED through
the framework's existing diagnostic task:

- POST: lights for 1.5 seconds, then flashes the reset reason.
- Joining Wi-Fi: slow amber blink.
- Healthy: blue `ops-api` in Morse, followed by three slow blinks.
- Degraded: red, mostly on; stalled server: rapid red blinking.
- Startup failure: repeating red flashes identifying the failed startup step.

`/api/v1/sys` reports the LED task's state as `status`. GPIO48 follows the
repository's N16R8 wiring and the owner confirmed visible blinking on this
board. DevKitC-1 v1.1 variants use GPIO38, so a replacement board's pin and
visible blinking must be checked rather than disabling the LED.

- **REST API** at `/api/v1`, in any wire format the client negotiates (JSON,
  msgpack, CBOR, protobuf), like housemetrics.
- **Same auth as housemetrics:** anyone on the LAN reads. Tokens
  (`Bearer it_...`) with scope `report` file and comment, and scope `triage`
  also changes issues. The admin password does everything, including tokens, and
  on a board only over HTTPS. Tokens are stored as SHA-256; each gets 240 writes an hour.
- **Dedup by fingerprint:** filing a fingerprint an issue already has bumps
  `count` and `last_seen`, adds an occurrence comment (at most hourly), and
  reopens a closed issue unless it was closed `wontfix` or `duplicate`.
- **Storage:** an append-only journal (length + CRC-32 + protobuf issue per
  change) plus a snapshot, in a plain directory: the desktop's disk now, the
  SD card on the P4 later. A torn last record from a power cut is cut on load. A failed
  write turns the tracker read-only (503, and a `fail` health check) rather
  than answering with lost data.
- `/.well-known/ops/health` adds `tracker.storage` and `tracker.issues`, so
  the SRE bot watches the tracker too.

## Run

```sh
cd miniframework
make run-tracker     # http://127.0.0.1:8090; TRACKER_ADMIN_PASSWORD (default "admin"), TRACKER_DATA (default .local/tracker)
make test-tracker    # tests, clippy, fmt
```

## API

| Route | Who | What |
|---|---|---|
| `GET /api/v1/issues?state=open\|closed\|all&label=a,b&assignee=&priority=&fingerprint=&q=&limit=&offset=` | anyone | Summaries, newest activity first |
| `POST /api/v1/issues` `{title, body, labels, assignee, priority, fingerprint}` | report | 201 new, or 200 `deduped` (and maybe `reopened`) |
| `GET /api/v1/issues/{id}` | anyone | The issue with comments, occurrences and events |
| `PATCH /api/v1/issues/{id}` `{title?, state?, resolution?, labels?, assignee?, priority?, comment?}` | triage | Only the fields present change; each change is an event |
| `POST /api/v1/issues/{id}/comments` `{body}` | report | |
| `GET /api/v1/labels` | anyone | Open and total counts per label |
| `GET/POST /api/v1/tokens`, `DELETE /api/v1/tokens/{id}` | admin | `POST {name, scope}` returns the secret once |
| `GET /api/v1/export` | admin | Every issue, one JSON object per line (backups) |

Limits: title 200 bytes, body 16 KiB, comment 4 KiB, 16 labels
(`a-z 0-9 - _ . : /`), 200 comments per issue (occurrences are dropped first).

## Not yet

- The P4 build (`esp32` binary, SD mount, Wi-Fi via the C6) is the next step on
  real hardware. Everything above runs on the desktop first.
- Tracker webhooks/email and richer text rendering. The Angular UI is built
  and deployed on ops.local; see DEPLOY.md for the OTA deployment receipts.


## Split UI and API hosts

The tracker API and its troubleshooting copy of the Angular UI run at
`https://ops-api.local`. The S2 frontend at `ops.local` uses the same
Angular bundle; on that hostname its API requests and uploads go to
`https://ops-api.local`. On the API board and localhost they stay same-origin.
Both HTTP and HTTPS `ops.local` origins are explicitly allowed, including
PATCH edits, Authorization/Content-Type preflights and readable error replies.
Authentication remains bearer-token based; CORS does not grant write access.
Trust the existing household CA on clients before cross-origin HTTPS calls.

API consumers (including SRE bots) must use `https://ops-api.local`; the
S2 is a static frontend, not an API proxy. Keep the S3 Angular assets bundled
until the transfer issue is diagnosed. The S2 was deployed on October 28;
see `../ops_web/README.md` for its firmware and live verification receipts.
