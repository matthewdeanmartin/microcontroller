# issue_tracker

A generic household issue tracker on miniframework, for `ops.local`. Anything
can file issues: the SRE bot, a board reporting its own bugs, a script, a person.
Nothing in it is SRE-specific.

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
- The web UI (tracker sprint 2).
