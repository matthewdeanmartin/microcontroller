# Neonleaf: agent notes

A pocket e-reader on a two-inch touch screen, with a Windows helper called Honya.

## Where things are

| Path | What |
|---|---|
| `src/` | The reader. The same code draws the simulator and the screen |
| `scripts/honya.py` | The Windows helper: library, sync, backups |
| `scripts/images.py` | Turns the built program into flash images; never opens a port |
| `components/` | A patched SD driver |

## Commands (Git Bash)

```sh
make check   # Rust and browser tests
make run     # simulator on http://127.0.0.1:3188
make honya   # the Windows helper
```

## The board

A Waveshare ESP32-S3-Touch-LCD-2, MAC `28:84:85:88:ce:28`, `neonleaf.local`. Books, positions and
reading history are in the `storage` partition. The board accepts only its paired PC.

Board work follows [../../miniframework/docs/BOARDS.md](../../miniframework/docs/BOARDS.md): `make firmware`,
`make image-check`, `make update PORT=`, `make undo PORT=`, `make probe ADDRESS=`.
**Never flash, erase, restart or relayout a board unless the owner asked for that in this
conversation.**

## Rules

- `scripts/identity.py` makes this PC's owner keys in `.local/`. Losing them locks the PC out of the reader. Never delete, print or commit them.
- Tests must not use a real reader. The simulator covers the same routes.
- Before writing something general, look in miniframework (`docs/RECIPES.md`, "Share code between apps"). Do not copy it here.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
