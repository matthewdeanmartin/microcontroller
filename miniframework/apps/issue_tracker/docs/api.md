# Issue tracker API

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
S2 is a static frontend, not an API proxy.
