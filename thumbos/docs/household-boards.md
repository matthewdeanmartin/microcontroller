# Five more household boards · December 20, 2026

For the next group see [Chonkster, Issue Tracker, NanaCoin and Merit Ledger](household-boards-2.md).

[My boards](../../boards/my-boards.md) has the hardware addresses, and the [deployment log](../DEPLOY_LOG.md) has the update records.

Run `./thumbos/fusuma` in Git Bash from the repository root. Open **Program Manager → Discover**. Double-click a connection for its primary window. A running S2 Mini can disappear from Windows Device Manager while serving HTTPS normally.

| Board | Using Shoji |
| --- | --- |
| [HouseMetrics](https://housemetrics.local/) · S2 Mini | Open the charts normally or select **Board UI** for 12 readings per page. Select a series for its value, sample dates and retention. **Storage** reports series and blocks used. |
| [Operations web host](https://ops.local/) · S2 Mini | View uptime, build and compressed web file sizes. The browser uses the separate `ops-api.local` board for issues and accounts. |
| [Game Matcher](https://gamematcher.local/) · C6 LCD | Sign in with email and PIN. Browse upcoming plans, dates, games, host and attendance. Use **Account** to sign out. Change plans and RSVP in the browser. |
| [Bot Manager](https://mastomini-bots.local/) · S3 | Sign in once. Filter by enabled bots or failed last runs and open a bot for totals. Switch to **Full desktop** for controls and editing. The SRE window stays separate. |
| [Documents](https://remotestorage.local/) · S3 | Open the normal file manager for transfers. **Board UI** offers a separate sign-in, ten document paths per page and account quota. Close this window to discard its local cookie. |

Each board builds the screen from its own data and advertises it as `rel=shoji` in `/.well-known/miniframework`. The shared Rust crate [shoji-ui](../shoji-ui/src/lib.rs) defines controls and links. Each app owns its views, access checks and queries. All five advertise `status:morse`. The S2 Minis use GPIO15. Game Matcher uses the RGB LED on GPIO8. Both S3s use GPIO48. Bot Manager keeps its configurable phrase and scheduler signals.

Program Manager adds the two new primary connections once, keeps existing preferences and respects **Forget**. Companion windows have distinct identities so they can coexist with the chart and document windows. The generic viewer uses same-origin HTTPS and session cookies. Bot Manager reuses the desktop's bearer session and falls back to the desktop client on older firmware.
