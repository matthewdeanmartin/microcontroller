# Install the issue tracker on ops-api.local

One board: an ESP32-S3 N16R8 DevKitC-1, MAC `a4:cb:8f:d5:21:88`, at `ops-api.local`
(192.168.1.165). It holds the household's issues.

[The board guide](../../docs/BOARDS.md) explains the commands. What was installed before is in
[the deployment log](spec/deploy-log.md).

## Update over Wi-Fi (the normal way)

In Git Bash, in `miniframework/`:

```sh
make test-tracker
make tracker-ota     # build, sign, send, and wait for the trial minute
```

The board goes back to the old version by itself if the new one is not healthy.

## Update over USB

In `miniframework/apps/issue_tracker/`:

```sh
make firmware
make image-check
make update PORT=COM21
make probe ADDRESS=192.168.1.165
```

`make undo PORT=COM21` puts the previous firmware back.

## Layout

[partitions.csv](partitions.csv) has two 3 MB app slots (`ota_0`, `ota_1`), `otadata`, `storage` (the
issues, on FAT, mounted at `/data`) and `coredump`. The table below is the first, older layout.

| Partition | Offset | Size | Holds |
|---|---|---|---|
| nvs | 0x9000 | 24 KiB | tokens (namespace `it`), Wi-Fi |
| phy_init | 0xf000 | 4 KiB | radio calibration |
| factory | 0x10000 | 3 MiB | the firmware (1.57 MB, 50%) |
| storage | 0x310000 | ~12.9 MiB | FAT on wear levelling, mounted at `/data`: `issues/journal.log`, `issues/snapshot.pb` |
| coredump | 0xFF0000 | 64 KiB | the last crash's backtrace |

The admin password is `TRACKER_ADMIN_PASSWORD` in `apps/issue_tracker/.env`
(gitignored). It's generated once and compiled in. Admin calls must use HTTPS.

## A new board

`make tracker-first-install` replaces the maker's demo on a new board. It needs a verified copy of
the demo (`FACTORY_BACKUP`, `FACTORY_SHA256`) and the board's MAC. Never run it, or
`tracker-relayout`, on the board above.
