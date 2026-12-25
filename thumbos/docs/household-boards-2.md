# Chonkster, Issue Tracker, NanaCoin and Merit Ledger

[Print replacement labels for the household boards](household-labels.html). Select the devices you want before printing.

December 20, 2026 · Open `./thumbos/fusuma` in Git Bash at the repository root and choose **Program Manager → Discover**. The client adds Issue Tracker and Merit Ledger to previously saved connections once. The new profiles include the board MAC, so a board replacement prompts a review.

## Using the windows

**Issue Tracker** on [ops-api.local](https://ops-api.local/) shows ten issues per page. Choose **Open**, **Closed** or **All**, then select a row to see the reporter, assignee, priority, resolution, description and five latest updates. The descriptions and comments are previews. Use the site for the complete history and editing. The separate **Operations web host** window on [ops.local](https://ops.local/) reports on the S2 that serves the web bundle.

**Merit Ledger** on [meritledger.local](https://meritledger.local/) opens a reader for the board's precept collections. Open a collection and select a precept for its text, source, quotation, references and review status. **Practices** shows publicly shared sequences. Private practices stay out of the list and detail screens, even with a member cookie. Use the website or touch menu for recording practice.

**Chonkster** retains its native file manager on USB and Wi-Fi. Select **Board UI (Wi-Fi)** to open the P4's server information window alongside it. This screen shows uptime, hardware address and ways to connect. It needs Wi-Fi even when the file manager uses USB. The server still uses the installation's own CA on port 8443.

**NanaCoin** remains a [browser application](https://nanacoin.local/). Its catalogue advertises the configured Morse light. The ledger, payments and account controls remain in the existing app.

## Maintenance notes

| Device | Verified identity | Result |
| --- | --- | --- |
| Issue Tracker S3 | `a4:cb:8f:d5:21:88` · COM14 | Signed update from ota_1 to ota_0 passed its trial. The one existing issue remained visible. All seven bundled assets and the SRE integration passed. |
| Chonkster P4 | `80:f1:b2:d7:26:0e` · COM4 | App-only write verified at 0x700000. USB and private-CA HTTPS checks passed. Flash responded, SD reported offline and the media index returned 503. No bulk transfer was started. |
| NanaCoin S3 | `ac:a7:04:2c:2c:04` · COM13 | App-only write verified at 0x10000. Both checks showed 11 users, 26 transactions and sequence 127. The balance and all 76 web assets passed the strict probe. |
| Merit Ledger S3 Touch 1.47 | `28:84:85:b1:70:e4` · COM12 | The app-only update passed and the AXS5106L reported its ID. The touch board lacks an RGB status LED. Internal memory, reader and web checks passed. Wi-Fi remained weak at −80 to −83 dBm. |
| Mastomini Bots S3 | `ac:a7:04:2c:38:b8` · COM5 | Already current. Rechecked health, catalogue and authentication boundaries without another write. |

Chonkster implements the discovery document directly on its own HTTPS server. [The catalogue](https://chonkster.local:8443/.well-known/miniframework) advertises `shoji` for the public information screen and `shoji-files` for the existing authenticated native stream. Public health covers the HTTPS listener only. The file API reports volume availability after authentication. Access to files, media, device grants and maintenance remains separate. The desktop uses the existing private certificate store exclusively for the Chonkster origin.

Merit Ledger's original image reported 10,487 bytes of free internal RAM. With a 1 KiB cutoff the server had 57,019 bytes at startup but only 25,143 after opening the precept library. With general allocations preferring PSRAM, the same sequence left 95,359 bytes free with zero failed allocations. The 32 KiB warning threshold stayed unchanged. The tests opened a collection and a reading, requested public practices and loaded the browser entry point. The desktop also verified discovery, the screen and both navigation links.
