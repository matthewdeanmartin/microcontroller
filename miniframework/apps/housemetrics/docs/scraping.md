# Choose what housemetrics collects

## Household scrape configuration

Edit `apps/housemetrics/config/scrapes.json` to define the household's scrape
destinations. The default file contains HTTP `/metrics` targets for
`mastomini.local`, `nanacoin.local`, `mastomini-bots.local`, and
`minicloud.local`, every 30 seconds. Minicloud lives in the sibling
`mastomini/minicloud_rs` project. These URLs read machine health only.

`make firmware` validates and embeds the file; it is applied before the scrape
worker starts. To select a different non-secret file, set
`HOUSEMETRICS_CONFIG` to its absolute path at build time. Invalid JSON,
duplicate names/URLs, credentials in URLs, more than 16 entries, and intervals
outside 5–3600 seconds stop the build. An empty `targets` list is valid.

Configured targets are reconciled with NVS on boot. Matching URLs reuse
previously entered targets and their IDs; file changes update their intervals
and URLs, and removing file entries removes only those managed targets.
Unrelated manual targets and device tokens survive. UI changes to a managed
target apply until the next boot; change the file for a permanent edit.
Unchanged configuration does not rewrite NVS. Keep admin passwords and bot/API
secrets out of this file; broader configuration reuse is not implemented.

The Dashboard's **Board** selector filters collected series by configured
source name, falling back to host/app tags for existing or pushed data. Series
are grouped by board, and up to eight can be graphed. **System** describes the
collector itself. **Devices** reports scrape errors for peers without data.
The S2 permits 64 series with a smaller raw-history pool: 691,200 bytes at
capacity, below the previous 706,560-byte budget. Retention depends on load.

For an isolated desktop preview, after `make web`:

```sh
cd apps/housemetrics
HOUSEMETRICS_ADDR=127.0.0.1:18089 HOUSEMETRICS_DATA=.local/observability-preview \
  cargo run --features bundled-web
```

The preview uses its development admin password unless configured. Do not run
`ui-smoke` on a live board: it seeds test metrics and creates a device. See
`apps/housemetrics/DEPLOY.md` for hardware deployment.
