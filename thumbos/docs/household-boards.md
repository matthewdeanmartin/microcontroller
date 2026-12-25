# Five more household boards · December 20, 2026

For the next group see [Chonkster, Issue Tracker, NanaCoin and Merit Ledger](household-boards-2.md).

Run `./thumbos/fusuma` in Git Bash from the repository root. Open **Program Manager → Discover**. Double-click a connection for its primary window. A running S2 Mini can disappear from Windows Device Manager while serving HTTPS normally.

| Board and hardware address | Using Shoji | Application image |
| --- | --- | ---: |
| [HouseMetrics](https://housemetrics.local/) · S2 Mini · `80:65:99:f0:1c:9c` | Open the charts normally or select **Board UI** for 12 readings per page. Select a series for its value, sample dates and retention. **Storage** reports series and blocks used. | 1,720,480 B |
| [Operations web host](https://ops.local/) · S2 Mini · `80:65:99:f0:7b:68` | View uptime, build and compressed web file sizes. The browser uses the separate `ops-api.local` board for issues and accounts. | 1,463,840 B |
| [Game Matcher](https://gamematcher.local/) · C6 LCD · `ac:eb:e6:1e:13:40` | Sign in with email and PIN. Browse upcoming plans, dates, games, host and attendance. Use **Account** to sign out. Change plans and RSVP in the browser. | 2,504,624 B |
| [Bot Manager](https://mastomini-bots.local/) · S3 · `ac:a7:04:2c:38:b8` | Sign in once. Filter by enabled bots or failed last runs and open a bot for totals. Switch to **Full desktop** for controls and editing. The SRE window stays separate. | 2,846,720 B |
| [Documents](https://remotestorage.local/) · S3 · `a4:cb:8f:d3:60:38` | Open the normal file manager for transfers. **Board UI** offers a separate sign-in, ten document paths per page and account quota. Close this window to discard its local cookie. | 2,423,952 B |

Each board builds the screen from its own data and advertises it as `rel=shoji` in `/.well-known/miniframework`. The shared Rust crate [shoji-ui](../shoji-ui/src/lib.rs) defines controls and links. Each app owns its views, access checks and queries. All five advertise `status:morse`. The S2 Minis use GPIO15. Game Matcher uses the RGB LED on GPIO8. Both S3s use GPIO48. Bot Manager keeps its configurable phrase and scheduler signals.

Program Manager adds the two new primary connections once, keeps existing preferences and respects **Forget**. Companion windows have distinct identities so they can coexist with the chart and document windows. The generic viewer uses same-origin HTTPS and session cookies. Bot Manager reuses the desktop's bearer session and falls back to the desktop client on older firmware.

## Deployment record

The five USB app writes were hash verified after checking chip identity and layout. Both S3 boards had a confirmed first slot and retained their boot selection. No updater wrote to the partitions holding settings or user records. Windows changed the S2 port numbers during the process. Read the MAC again if Windows assigns a different port. The web host needed a manual reset after the automatic restart.

HouseMetrics holds recent samples in RAM. Before reboot a private local snapshot captured 64 series and 2,150 raw readings in `miniframework/.local/housemetrics-pre-shoji-20261220.json`. The live graphs start again from the reboot. The snapshot is outside version control. Game Matcher has 116,816 bytes remaining in its application partition.

The Windows client followed the advertised catalogue, public controls and health link on each physical device with household CA and hostname checks enabled. Health returned OK on all five. Both S2s passed exact asset and cache checks. The Bots and remoteStorage probes, live chart fetch and legacy document access checks passed. Authenticated paths were tested with local fixtures. See [the screen protocol and read-only test command](board-served.md).
