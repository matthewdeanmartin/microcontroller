# Household applications and board accessories

Sprints 58–73 · December 20, 2026

Open Git Bash at the microcontroller repository root and run `./thumbos/fusuma`. Press **F10** to open the program menu. Select **Bot Manager** to manage the roster, or **SRE Monitor** to see fleet health. Both windows can be open together. Double-click a green entry in Program Manager to pick a specific board. Use **Discover** after powering up a board.

The original three clients use the existing HTTPS APIs on the boards. [TownSquare now also renders the screens published by Mastomini](board-served.md#townsquare-on-mastomini--december-20). The desktop owns the windows, text editors, image decoding and charts. The existing web apps continue to work. All images on this page show offline sample data.

## Bot Manager · 62–63

See the [household bot roadmap](program-manager.md#household-bot-roadmap) for planned work.

![Bot Manager roster and details in the Windows 3.11 style](bots.png)

1. Sign in with the existing Mastomini Bots administrator password. **Review** collects missing setup, profile problems, retries and failed last runs or checks. **Busy** collects running and queued work. Sort by name, review status or next run. Search across the name, ID, description, schedule and instance.
2. Select a bot. **Overview** shows its schedule, run and failure counts and latest check and run. Click **Activity** to load the most recent 200 service events and filter them by the selected bot. Click the tab again to refresh. **Refresh roster** reloads current state after a queued action.
3. Under **Settings**, search for a field by label, help, group or key. Personality text, schedules, time zones and conditional fields come from the bot's own settings definitions. Keys only show whether they are configured. Use the web admin for credentials, provisioning and instance changes.
4. **Review changes** compares original and proposed values. Confirm to apply only those fields to that bot. Shoji rereads the bot first and rejects a conflicting value. The board has no atomic compare-and-swap on this endpoint, so avoid making concurrent edits in another client. Apply or discard before switching bots.
5. **Pause**, **Enable**, **Check**, **Check model** and **Run now** each require confirmation. Running a bot can publish to the household or invoke other services. A model check can incur a provider charge. There is no bulk-run button.

The optional standalone command is `make bots` in `thumbos`.

## TownSquare · 60–61

![TownSquare with a sample household timeline](town.png)

Choose **Authorize in Mastomini**. Sign in to Mastomini in the browser, approve read and write access, then paste the single-use code into TownSquare. This uses the server's out-of-band OAuth flow with PKCE. An existing access token also works. Signing out revokes the token, including a manually supplied one, so use a dedicated token.

Choose **Home**, **Local** or **Notifications**. Click an account name for its profile and posts, **Thread** for the conversation, or **Older** for another page. **Mark read** updates the notifications marker. New posts and replies have audience selectors. Publishing and boosting require confirmation. The client renders plain text and permits image previews only from the service origin. Local Mastomini posts currently supply no image attachments. Remote posts can include previews proxied by Mastomini. Image upload is outside this release.

Use `make town` to launch it separately.

## Post Office · 64–65

![Post Office folder list and reading pane](mail.png)

Use a Home Mail account and password. Switch folders, filter headers, open a message and explicitly mark it read or unread. Moving mail to Trash is reversible. **Write** and **Reply** support household addresses and the directory picker. Save a draft and reopen it from Drafts. Attachments are saved through a local file picker and never auto-open. HTML is displayed as plain text.

A single attachment can contain at most 24 KiB. The complete MIME message must fit 64 KiB after encoding. If a delivery loses its response, retry the unchanged message from the same editor. Shoji retains the original bytes and receipt key in memory. Editing the draft or closing the editor ends that retry guarantee. After an uncertain result, check Sent before starting a new message.

Use `make mail` for the standalone window. The S3 now opens a [board-served folder browser](board-served.md#home-mail) after sign-in. Choose **Full desktop** for the reading pane and editing features shown above.

## Registry and sign-in · 58–59

Previously saved households gain entries for `mastomini.local`, `mastomini-bots.local` and `homemail.local`. A custom saved SRE origin is reused for Bot Manager. Discover checks the advertised application and board MAC, groups requests by origin, and keeps the two apps on the bots board as separate windows. An unexpected board or application blocks launching from that profile. The SDK exposes device metadata and file, timer and telemetry capabilities. Sensor availability still depends on each response.

The three new apps can keep their respective sessions in memory until the desktop exits. The option is off initially. Each session belongs to a single app and HTTPS origin. Standalone windows have separate processes. The older SRE Monitor retains its own operator login. Sign out explicitly to revoke a session on the server. Passwords, cookies and bearer tokens stay out of desktop settings. TownSquare saves the public OAuth client ID for each origin. A session expiry prompts for login again. Return as the same account to recover pending edits.

## Accessories · 66–72

Open **Accessories** in Program Manager or use the right column under **F10**. These utilities use the board's network API. Chonkster needs the configured desktop grants and a working Wi-Fi route. USB alone can still run the original File Manager.

| Sprint | Accessory | Use |
|---|---|---|
| 66 | Disk Map | Inspect the listed bytes in each subtree. Click a rectangle or folder to zoom, then **Up** to return. Totals exclude hidden files and filesystem overhead. |
| 66 | File Finder | Filter a recursive listing by path, extension, minimum or maximum KiB, and date since YYYY-MM-DD in UTC. Copy a matching path. |
| 67 | Photo Album | Open JPEG and PNG files up to 8 MiB. The five most recently viewed pictures supply thumbnails. Slideshow advances every five seconds. |
| 68 | Signal Meter | Sample station RSSI, channel and disconnect count. Signal strength alone cannot predict transfer speed. |
| 68 | Network Neighborhood | Discover devices, inspect connection state and launch a verified application. |
| 69 | Board Clock | View an analog clock, UTC and approximate offset from the PC. Unset clocks show uptime. On Chonkster, **Set clock from PC** updates the board's system clock for this boot. |
| 69 | Thermograph | Graph up to 120 chip temperature readings per board. Enable comparison and automatic sampling to rotate boards, one per 15 seconds. A change over 5 °C from the sample mean is flagged. |
| 70 | Power Monitor | Track the reported reset cause, brownouts and observed restarts while sampling. No power draw is inferred. A short interruption between samples may go unseen. |
| 71 | Disk Doctor | Read a selected file up to 8 MiB, compute SHA-256 and optionally compare it. Inspect inactive upload stages with the owner grant. No repair, deletion or resume operation runs. |
| 72 | Stopwatch & Alarm | Start, pause or reset the stopwatch. Set a countdown up to seven days, or the next occurrence of a UTC time. The board retains both in RAM until reboot. The alert appears in the open window or when next opened. There is no audible or push alert. |

Recursive scans stop at 96 folders, 5,000 entries or a 60-second budget checked between folders. An in-flight request can finish before Stop takes effect. A partial listing is labelled. The tools never mount an ejected SD card.

![Disk Map of sample files](map.png)

## Reproduction · 73

Run from Git Bash in `thumbos`. The normal build does not depend on the neighboring service projects.

```bash
make build
make contracts
make desktop-screens
cargo clippy --locked --all-targets -- -D warnings
```

**Contracts** uses the sibling Mastomini and Mastomini Bots checkouts plus Home Mail in this monorepo. It creates disposable local fixtures in `.local`, exercises the Mastomini OAuth and social routes in memory, loads all 17 bots and 389 settings from an empty in-memory bot service, and checks an outgoing MIME message with Home Mail's validator. It does not contact real services. The projects have separate lockfiles.

**Desktop screens** runs with discovery disabled in a separate settings directory, captures all seven styles and 13 new windows, then restores a normal client build. The in-process test also renders all 13 windows in each style at 800×520 and 1280×800 and checks for failed or off-desktop windows.

**Hardware during these sprints** was verified on Chonkster. For the newer Party and Mastomini checks see [board-served Shoji](board-served.md). See the [deployment receipt](p4.md). The [desktop overview](fusuma.md) explains window management and keyboard shortcuts. Live login and delivery on the household services remain to be checked when the boards are available.

## Household bot controls

Reopen Fusuma with `./thumbos/fusuma` in Git Bash. Use **Full desktop** after signing in to TownSquare or Bot Manager. These controls use the same board APIs as the websites.

- **TownSquare → a local author → Local activity report** reads the last 24 hours or seven days using an existing follower session. Review the hourly totals and anonymized incident history before saving JSON. Only recognized SRE wording contributes incident details. Missing access is reported separately from zero posts. Keep the member session and private posts on the machine.
- **Bot Manager → SRE → Incidents** shows why the last checks did or did not publish. **Mute 1 hour** pauses incident posts for one board while its raw health checks continue. The default policy opens one thread after three consecutive misses and closes it with one reply after two consecutive valid first-attempt health responses. A retry-only success, missing endpoint or skipped scheduled interval interrupts confirmation. Each board shows the last probe outcome and reason for posting or waiting. **Settings** includes a daily digest time and a legacy posting option.
- **Bot Manager → Fishtank → Preview** draws the board's next four-, six- and eight-resident views using pixel sprites. Hover to identify an animal or bubble. Choose **Settings → Residents** to switch. Eight preserves the previous tank.
- **Bot Manager → Civilization in a Shoebox → Settings** offers automatic reopening and optional early closure. No votes means the same question is renewed without prompting the model. Disable automatic reopening to use **Reopen this choice** after a silent poll. With early closure enabled, choose solo or two votes. The next check after 12 hours can close a qualifying poll.

Five model-using bots have a **Use tested models** toggle in **Settings**. Turn it off to restore saved model choices. The board's browser admin UI under **Device → OpenRouter** shows its local annual spending guard. SRE runs entirely in Rust, including legacy summaries. See `mastomini_bots/MODEL_REPORT.md` for measured costs and comparisons.

The bot repository has the detailed operator guide in `mastomini_bots/HOUSEHOLD.md` and the synthetic Windows benchmark in `mastomini_bots/scripts/bot_bench.py`. The default benchmark is offline.
