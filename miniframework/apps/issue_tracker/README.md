# Issue tracker

A small issue tracker for a house, on an ESP32-S3. People file issues from a website, and boards, bots and scripts file
their own over a REST API.

It suits things that report the same problem again and again: a repeat report adds to the existing issue instead of
opening another.

## Install

On a PC, in `miniframework/`:

```sh
(cd web && npm ci)
make run-tracker-bundle        # http://127.0.0.1:8090, password "admin"
```

For a board, follow [Install an app](../../docs/INSTALL.md) and then [DEPLOY.md](DEPLOY.md). It needs an
[S3 N16R8](../../../boards/BOARD_SKILL_ESP32_S3_N16R8.md). `make tracker-first-install` sets up a new one.

## Use

Sign in as admin to make tokens. A `report` token can file and comment. A `triage` token can also change issues.

```sh
curl -H "Authorization: Bearer it_..." -H "Content-Type: application/json" \
  -d '{"title":"Freezer is warm","labels":["kitchen"],"fingerprint":"freezer-temp"}' \
  http://127.0.0.1:8090/api/v1/issues
```

- **The fingerprint identifies the problem.** Filing it again raises the issue's count. It reopens a closed issue,
  unless that was closed as `wontfix` or `duplicate`.
- **`GET /api/v1/export`** downloads everything, one JSON object per line. Use it for backups.
- Updates arrive over Wi-Fi, signed, and undo themselves if the new version isn't healthy.

[API and limits](docs/api.md)

## Prior art

- **[Sentry](https://docs.sentry.io/concepts/data-management/event-grouping/)** groups repeat errors by fingerprint,
  which is the same idea. It is built for application errors and needs a real server.
- **[Gitea](https://about.gitea.com/)** or GitHub Issues are better if your issues belong to code, or if you need
  notifications, attachments and search across years.

## Limits

- **Anyone on your network can read every issue.** Only changes need a token.
- No email or other notifications.
- Issues are saved in an append-only journal on the board. If a write fails, it becomes read-only instead of losing
  data. There is no automatic backup.
- The status light uses GPIO48. Some S3 boards have it on GPIO38.
