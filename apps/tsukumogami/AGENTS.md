# Tsukumogami: agent notes

Tsuku, an agent that runs on its own ESP32-P4 at `tsuku.local`, with voice control.

## Where things are

| Path | What |
|---|---|
| `src/engine.rs` | The agent's runtime |
| `src/gallary.rs` | The tasks people can start |
| `SOUL.md` | The seed personality |
| `docs/operations.md` | Trust, pairing and recovery |
| `../kikimimi/` | The Windows voice panel |
| `../kotodama/` | The Windows speaker |

## Commands (Git Bash)

```sh
make check    # offline tests
make run      # simulator on http://127.0.0.1:3187
make ui-test  # browser tests
```

## The board

An ESP32-P4, MAC `e8:f6:0a:e8:1d:6e`. The journal and credentials are in the `nvs` and `storage`
partitions; speech models are in `model`. The app must stay in the first 16 MB of flash.

Board work follows [../../miniframework/docs/BOARDS.md](../../miniframework/docs/BOARDS.md): `make firmware`,
`make image-check`, `make update PORT=`, `make undo PORT=`, `make probe ADDRESS=`.
**Never flash, erase, restart or relayout a board unless the owner asked for that in this
conversation.**

## Rules

- Tools run with the household's authority. Never widen what the agent may do without asking the owner.
- Cloud tasks cost money. Use the simulator and mocks in tests.
- The OpenRouter key goes in with `make arm`. Never print or commit it.
- Before writing something general, look in miniframework (`docs/RECIPES.md`, "Share code between apps"). Do not copy it here.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
