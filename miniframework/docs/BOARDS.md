# Working on a household board

Every app has the same commands, run in the app's folder from Git Bash. They come from
[`tools/board.mk`](../tools/board.mk) and the Python tool [`tools/boardsafe`](../tools/boardsafe).

| Command | What it does | Touches the board? |
|---|---|---|
| `make firmware` | Builds the image | No |
| `make image-check` | Is this image for this board, does it fit, and which commits is it from? | No |
| `make update PORT=COMn` | Saves the running app on this PC, then installs the new one | Writes the app only |
| `make undo PORT=COMn` | Puts back the app the last update replaced | Writes the app only |
| `make relayout PORT=COMn` | Once, when a new layout adds partitions | See below |
| `make boot-log PORT=COMn` | Restarts the board and shows how it boots | Restarts it |
| `make probe ADDRESS=ip` | Strict check of the live board: TLS, identity, commits, site, `/ca` | Reads only |

`make boards` in `miniframework/` lists every board of every app with its address, and fails if two
apps claim the same one.

## A normal update

```sh
git status                      # commit first: a build of uncommitted code is refused
make firmware
make image-check                # read the "Source" line
make update PORT=COM9
make probe ADDRESS=192.168.1.x
```

If it misbehaves: `make undo PORT=COM9`.

- `update` stops before writing if the chip, the chip's address (MAC) or the partition table is not
  what the app's `boards.py` says, or the image is another board's.
- Settings, accounts, ledgers and Wi-Fi are never written.
- `DRY_RUN=1` prints the plan and opens no port. `TRIAL=1` accepts uncommitted code.
- An S2 board has no reset chip. Hold BOOT, tap RST, release BOOT, then run the command. Tap RST
  afterwards.
- Undo restores the program, not the data. If the newer firmware changed how it stores something, the
  older one may refuse to start; install a fixed build instead.
- Copies go to the app's `.local/board-copies/`. They contain the Wi-Fi password and the board's TLS
  key. Never commit or share them.

## Which code is a board running?

Every image records two commits, the app's and miniframework's. A `+` means uncommitted changes.
They appear in the boot log, in `/api/v1/sys` (`app_commit`, `framework_commit`), in
`make image-check` and in `make probe`. Changes to `*.md` files do not count.

## Changing a partition table

A board's table never changes during an update. If an app needs a new partition:

1. Copy the current `partitions.csv` to `partitions-vN.csv` and list it in `older_partitions` in
   `boards.py`. Boards with either table still accept updates.
2. Add the new partition in flash that no partition uses. Everything that exists keeps its offset and
   size.
3. The owner runs `make relayout PORT=COMn`. It prints a plan, and does the work only when run again
   with `CONFIRM_MAC=`. It copies the board's data to the PC, writes the new table last, and then
   checks that the data is unchanged.

It refuses any table that moves, shrinks or drops something. Firmware must also run on the old table,
because the update comes first.

## What each app has

| App | Second app slot | Update over Wi-Fi | Crash reports |
|---|---|---|---|
| issue_tracker, mastomini_bots | yes | yes, undone by itself if it fails | yes |
| partylocal, remotestorage, neonleaf | yes | not wired up | yes |
| nanacoin (S3) | after `make relayout` | not wired up | after `make relayout` |
| tsukumogami | no | no | after `make relayout` |
| mastomini, merit_ledger, gamematcher, housemetrics, ops_web | no | no | yes |
| homemail, minicloud | no | no | no |

`make undo` works for all of them.

homemail and minicloud have no crash reports because their storage partition fills the rest of the
flash; making room would mean moving stored mail or messages. mastomini has no free 4 MB slot in the
first 16 MB, which is all the P4 can run a program from.

## Rules for everyone, bots included

- Never flash, erase, restart or relayout a board unless the owner asked for that in this
  conversation. Reading `/api/v1/sys`, `/api/v1/log.txt` and `make probe` is fine.
- `make flash`, `install` and `provision` erase a board. They are for a new board only.
- Replacing a board is a deliberate edit of `mac` in `boards.py`. Blank it in the app that gave the
  board up.
- Never create a certificate authority. Never erase NVS to get past an error.
