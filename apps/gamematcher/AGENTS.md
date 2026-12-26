# Game Matcher: agent notes

A household game-night planner at `gamematcher.local`.

## Where things are

| Path | What |
|---|---|
| `api/` | The server and firmware. `src/api.rs` routes requests; `src/api/` has one file per topic |
| `api/src/screen/` | The cards on the board's own screen |
| `ui/` | The Angular client |
| `spec/` | Decisions and sprints |

## Commands (Git Bash)

```sh
make check       # the full gate
make run         # API on http://127.0.0.1:8088
make run-bundle  # UI and API together
```

## The board

A Waveshare ESP32-C6-LCD-1.47, MAC `ac:eb:e6:1e:13:40`. It holds real accounts and plans in the
`gmstate` partition. The app must fit 2.5 MB and is over 90% full, so check the size after adding
a dependency. The C6 has no PSRAM and no floating-point unit.

Board work follows [../../miniframework/docs/BOARDS.md](../../miniframework/docs/BOARDS.md): `make firmware`,
`make image-check`, `make update PORT=`, `make undo PORT=`, `make probe ADDRESS=`.
**Never flash, erase, restart or relayout a board unless the owner asked for that in this
conversation.**

## Rules

- **Wire and storage numbers are forever.** In `message!`, append fields with new numbers; never renumber or reuse one. New firmware must read what old firmware stored.
- Before writing something general, look in miniframework (`docs/RECIPES.md`, "Share code between apps"). Do not copy it here.
- No test posts to Mastodon and no test mail to real people.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
