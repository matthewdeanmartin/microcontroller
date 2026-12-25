# Party and board-served Shoji UI

See also [HouseMetrics, Operations, Game Matcher, Bot Manager and Documents](household-boards.md).

Sprint 74 · December 20, 2026

In Git Bash at the repository root, run `./thumbos/fusuma`. Press **F10 → Party**. To choose a particular device, use **Program Manager → Discover**, then double-click the application. `make party` in `thumbos` builds and opens the standalone window. The [Party website](https://party.local/) still works independently.

![Party in the Windows 3.11 style, with offline sample events](party.png)

## Using Party

Browse upcoming events, past events and clubs as a guest. Use the filter to narrow the current page. Open a row for details. **Back** requests the previous page again. **Home** returns to the board’s starting page. **Refresh** fetches current data. **Health** follows the advertised health link. **Endpoints** shows the paths supplied by this board.

Use **Sign in** with a Party display name or email and PIN. The board supplies the controls available to that account. These can include joining or leaving a club, creating a club, scheduling an event, opening the guest list, answering an invitation and marking notices read. Setting up accounts, other sign-in methods, advanced scheduling and administration remain in the web application.

Review the operation and its destination before confirming. A scheduled event can trigger real invitations or reminders. If the connection drops during a save, refresh and check the board before trying again. Closing a window drops its local session cookie. Use **Account → Sign out** to end the session at the board.

## How it works

Party builds the screen in Rust on the ESP32. It reads current data, applies the viewer's permissions and sends one JSON document. Fusuma draws that document with local controls and handles focus, typing, filtering, window movement and themes. The same client can open a new application that uses this vocabulary. Adding a widget the client has never seen still needs a client update.

1. Program Manager looks for registered HTTPS origins and household `_https._tcp.local.` announcements. A board can advertise `about=/.well-known/miniframework`. The client checks the certificate, app identity and saved board MAC.
2. Fetch [the catalogue](https://party.local/.well-known/miniframework) with `GET /.well-known/miniframework`. The `miniframework.about/1` response includes `app`, `title`, `board.mac` and a `links` array. Read the `href` for each `rel`. Party publishes `shoji` at [its screen endpoint](https://party.local/api/v1/shoji) and `health` at [its health check](https://party.local/.well-known/ops/health).
3. Request the advertised Shoji path with `Accept: application/json`. An example for a different application follows.

```json
{
  "schema": "shoji.ui/1",
  "heading": "Garden",
  "account": "",
  "navigation": [
    {"kind":"link", "label":"Today", "method":"GET", "target":"?page=today"}
  ],
  "controls": [
    {"kind":"text", "label":"Greenhouse", "value":"22 °C"},
    {"kind":"text_input", "name":"note", "label":"Observation"},
    {"kind":"submit", "label":"Save", "method":"POST",
     "target":"/api/v1/notes", "next":"?page=today"}
  ]
}
```

4. Navigation and rows append the supplied query to the advertised Shoji path. After explicit confirmation the client submits a JSON object to a same-origin REST route. On success it fetches the query in `next`. The board remains responsible for authentication, validation, visibility, permissions and persistence.

## Version 1 vocabulary

| Controls | Meaning |
| --- | --- |
| `text`, `date` | Display a label and value or Unix time in seconds. |
| `link`, `row` | GET a query on the same UI endpoint. Rows may include detail and time. |
| `text_input`, `multiline`, `password`, `choice` | String fields. Choices come from `options`. Passwords start empty. |
| `number`, `datetime` | Unsigned integer or a local date and time converted to Unix seconds. Local time uses the computer's offset, falling back to UTC when unavailable. |
| `check_id` | Checked numeric IDs under the same name form an array. Use `options: ["on"]` to preselect. |
| `integer`, `constant` | Hidden integer and string values, including revision numbers. The server must validate them like any other input. |
| `submit` | Confirm a POST or PUT of all fields to a path under `/api/v1/`. |

Use root-relative paths and simple ASCII query keys and values. The client rejects redirects, remote targets, traversal, unsupported controls and unknown versions. There are no downloaded executables, scripts or local file commands. The renderer limits a document to 24 navigation links and 1,024 controls. Each window keeps its own session in memory. Party marks the screen response private and disables caching.

Party has a built-in shortcut. Unknown applications publishing a valid Shoji link appear under the title from their catalogue. To add one manually select **Board-served Shoji** and enter its HTTPS origin. Existing adapters such as Post Office and TownSquare continue to render their own interfaces using REST. Older services can still identify themselves through `/api/v1/sys`.

## Build and checks

The board code is in the sibling repository at `partylocal/api/src/shoji.rs`. The generic viewer is in `thumbos/src/bin/shoji-server/suite/served.rs`. The firmware includes Party's web bundle as before. A laptop needs the Shoji runtime once and can load a compatible board UI without installing application-specific assets.

- `make contracts` uses disposable data in the neighboring services. It renders 16 Party screens, then replays Shoji-generated sign-in, club creation, scheduling and RSVP requests against a second in-memory instance.
- `make desktop-screens` takes offline screenshots. The layout tests cover seven themes at two sizes.
- The December 20 app-only update on COM6 used 2,649,696 bytes of the 4 MiB application partition. The board reconnected with setup complete, clock synchronized and health OK. The Angular entry point, REST listings and guest screens returned successfully. The public listings retained four clubs and six events. Live checks used reads only after the update. Authenticated changes were tested in memory.
- To repeat the read-only client check with Git Bash inside `thumbos`, run `SHOJI_SERVICE=https://party.local CARGO_TARGET_DIR=target/desktop cargo test --locked --bin shoji-server live_public_screen -- --ignored`. If needed, set `SHOJI_SERVICE_IP` to the board's current address while retaining the hostname for HTTPS.

## TownSquare on Mastomini · December 20

Choose **F10 → TownSquare** and authorize with the existing Mastomini OAuth flow. After sign-in Shoji requests the catalogue and follows the board's `shoji` link. The board sends the Home, Local and Bookmarks navigation it can offer to this account. Posting, replies, favourites and bookmarks still go through Mastomini's existing scoped endpoints. The board emits up to twelve entries per page. Direct message text uses the same authenticated session as the API. Filtered entries are omitted and sensitive posts require a reveal.

Choose **Full desktop** for the existing REST client, including remote posts, notifications, threads, profile tools and media. Use **Board UI** to switch back. Save or discard drafts before switching. The same login stays active. On older Mastomini firmware without a Shoji link the window opens the desktop client automatically. The sign-in and authorization UI remains local.

The [Mastomini catalogue](https://mastomini.local/.well-known/miniframework) also advertises the web app and instance information. The guest [Shoji screen](https://mastomini.local/api/v1/shoji) has sign-in instructions. Only authorized requests can see a timeline. The in-memory contracts exercise six signed-in screens and the Mastodon API. Live checks use public data only.

## Home Mail

Reopen Fusuma and choose **F10 → Post Office**. Sign in once. Home Mail now supplies the folder browser, six newest messages at a time and plain-text previews. **Older** continues with the next group. **Newest** returns to the top. Reading a preview preserves unread status.

Choose **Full desktop** to compose, reply, manage read status, see attachments or open longer messages. Save or discard edits before returning to **Board UI**. Both views share the same session. Boards with no Shoji link still open the full client. A guest opening [the screen directly](https://homemail.local/mail-api/shoji) sees only sign-in instructions.

The S3 passed live checks for certificate identity, catalogue discovery, guest navigation, health and all three mail listeners on December 20. Disposable mailboxes covered login, paging, sign-out and account isolation. Live checks did not open personal mail.
