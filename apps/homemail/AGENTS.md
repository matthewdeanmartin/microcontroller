# Home Mail: agent notes

A household mail server (SMTP, IMAP and webmail) at `homemail.local`.

## Where things are

| Path | What |
|---|---|
| `src/` | The server. `src/bin/desktop.rs` runs on a PC, `src/bin/s3.rs` on the board |
| `web/` | The Angular webmail; `build.rs` builds it |
| `tests/` | Protocol tests |

## Commands (Git Bash)

```sh
make check  # the full gate
make run    # on this PC; see README.md for accounts
make web    # rebuild the webmail
```

## The board

An ESP32-S3 N16R8, MAC `a4:cb:8f:d3:4e:a4`. **It holds the household's real mail** on a FAT
partition that fills the flash, and there is no second copy.

Board work follows [../../miniframework/docs/BOARDS.md](../../miniframework/docs/BOARDS.md): `make firmware`,
`make image-check`, `make update PORT=`, `make undo PORT=`, `make probe ADDRESS=`.
**Never flash, erase, restart or relayout a board unless the owner asked for that in this
conversation.**

## Rules

- A message is acknowledged only after it is stored. Keep it that way.
- Stored messages and flags must stay readable by every later firmware.
- Never load remote images from a message.
- Never send mail to a real address in a test.
- Before writing something general, look in miniframework (`docs/RECIPES.md`, "Share code between apps"). Do not copy it here.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
