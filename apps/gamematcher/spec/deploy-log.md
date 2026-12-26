# Game Matcher deployment log

## Deployments

### 2026-12-25: latest framework

App-only update over COM9, app and framework `460d20df33`, 2,524,896 of 2,621,440 bytes (96.3%). Every record loaded, with 3 accounts
and 6 games as before. The strict probe passed.

### 2026-10-19: ops health endpoint (SRE sprint 0)

- Owner attached the board for this flash. COM17, composite and esptool base
  MAC `ac:eb:e6:1e:13:40`, 8 MB flash. `make check` passed.
- `make update`: app 2,408,576 / 2,621,440 bytes (91.9%), written at
  `0x10000` only, hash verified. No backup (owner's choice; slow USB).
- Before: build `4b10110+`, setup done, `clock_synced: false`. After: build
  `6f335bf`, setup done, clock synced, HTTP and strict HTTPS (household CA,
  `--ssl-no-revoke`) status 200 at `192.168.1.163`.
- Health all `ok`: 88 KiB internal free (lowest 56 KiB), largest block
  55 KiB, −66 dBm, snapshot slot current, 2/32 accounts, 6/256 games.
- Logs: `.local/ops-deploy-*.log`.
