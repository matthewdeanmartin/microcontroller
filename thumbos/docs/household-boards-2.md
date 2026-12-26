# Chonkster, Issue Tracker, NanaCoin and Merit Ledger

[Print replacement labels for the household boards](household-labels.html). Select the devices you want before printing.

December 20, 2026 · Open `./thumbos/fusuma` in Git Bash at the repository root and choose **Program Manager → Discover**. The client adds Issue Tracker and Merit Ledger to previously saved connections once. The new profiles include the board MAC, so a board replacement prompts a review.

## Using the windows

**Issue Tracker** on [ops-api.local](https://ops-api.local/) shows ten issues per page. Choose **Open**, **Closed** or **All**, then select a row to see the reporter, assignee, priority, resolution, description and five latest updates. The descriptions and comments are previews. Use the site for the complete history and editing. The separate **Operations web host** window on [ops.local](https://ops.local/) reports on the S2 that serves the web bundle.

**Merit Ledger** on [meritledger.local](https://meritledger.local/) opens a reader for the board's precept collections. Open a collection and select a precept for its text, source, quotation, references and review status. **Practices** shows publicly shared sequences. Private practices stay out of the list and detail screens, even with a member cookie. Use the website or touch menu for recording practice.

**Chonkster** retains its native file manager on USB and Wi-Fi. Select **Board UI (Wi-Fi)** to open the P4's server information window alongside it. This screen shows uptime, hardware address and ways to connect. It needs Wi-Fi even when the file manager uses USB. The server still uses the installation's own CA on port 8443.

**NanaCoin** remains a [browser application](https://nanacoin.local/). Its catalogue advertises the configured Morse light. The ledger, payments and account controls remain in the existing app.

## How Chonkster is discovered

Chonkster implements the discovery document directly on its own HTTPS server. [The catalogue](https://chonkster.local:8443/.well-known/miniframework) advertises `shoji` for the public information screen and `shoji-files` for the existing authenticated native stream. Public health covers the HTTPS listener only. The file API reports volume availability after authentication. Access to files, media, device grants and maintenance remains separate. The desktop uses the existing private certificate store exclusively for the Chonkster origin.

The update records are in the [deployment log](../DEPLOY_LOG.md).
