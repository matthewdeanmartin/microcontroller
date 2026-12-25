# Kotodama: agent notes

Speaks household messages aloud through a Windows PC. A Windows program, not firmware: it has no
board. It uses miniframework for its web server.

## Commands (Git Bash)

```sh
cargo test --locked      # the tests; Windows only
make open                # start it and open its panel
```

## Rules

- Mute always wins, and quiet hours apply to everything except a person's own preview.
- Never play sound in a test.
- Messages stay in memory only. Do not log their text.
- Before writing something general, look in miniframework (`docs/RECIPES.md`, "Share code between apps"). Do not copy it here.

Leave commits, branches and tags to the owner unless asked. No co-author or generated-by lines.
