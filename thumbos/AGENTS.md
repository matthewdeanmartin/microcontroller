# thumbOS: agent notes

A Windows desktop (Fusuma) and text client (Shoji) for the household boards, and firmware for the
P4 board "Chonkster". `shoji-model` and `shoji-ui` define the screens that boards serve; many
miniframework apps depend on `shoji-ui`.

## Commands (Git Bash)

```sh
make check     # tests for the default targets
make sim       # the simulator
make manager   # the Windows desktop
```

## Rules

- **Changing `shoji-ui` or `shoji-model` changes what running boards and older clients exchange.** Add
  fields; never rename or remove one. Then run the tests of every app that lists `shoji-ui` in its
  `Cargo.toml`, in this repo and in mastomini, merit_ledger and remotestorage.
- `make deploy` writes to Chonkster. Never run it, or anything that opens a USB port, unless the owner
  asked for that in this conversation. The board's files are real.
- `media-sync-public` publishes videos on the home network. Ask first.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
