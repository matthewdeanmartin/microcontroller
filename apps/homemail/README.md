# homemail

Home Mail is a household mail server written in Rust. Thunderbird submits mail over authenticated SMTP with implicit TLS. Each local delivery stores the original MIME and the complete recipient envelope in one checksummed journal record. Each account has Inbox, Sent, Drafts and Trash and can create additional folders in Thunderbird. IMAP supports subscriptions, flags, search, MIME and partial body fetches, copy, move and expunge. Message IDs survive moves of neighboring messages, reconnects and reboots. Copies share the stored MIME bytes.

Thunderbird tags are stored with each message and follow it into archive folders such as `Archives/2026`. IMAP IDLE pushes arrivals, tag changes and expunges to a selected mailbox. UIDPLUS returns the new UIDs for appends and copies and lets a client permanently delete just the UIDs it selected. A move assigns a new UID in the destination mailbox. Renaming a folder preserves its UIDVALIDITY and message UIDs.

## Household webmail

Open the board’s HTTPS home page and sign in with a household name or address. Compose a message or reply on a phone or tablet. **Save draft** makes the draft available in Thunderbird. While typing, edits also stay on the current device. Attachments are limited to 24 KiB each and the entire encoded message to 64 KiB. A send interrupted after delivery can be retried using the same saved request.

The Angular client keeps downloaded mail in account-scoped IndexedDB, groups conversations, searches cached text and displays plain text. Remote images are never loaded from a message. Signing out clears the local mail cache. The Rust API and IMAP share the same mailbox state. Expunging removes access to a message from that folder. Reclaiming journal space on flash and SD belongs to the storage sprint.


## Desktop

On a mounted mail volume without an owner, open **First-time account setup** on the home page or visit `/setup` over HTTPS. Choose a name such as `matt` (also accepted as `matt@home.local`) and confirm its password. The Rust server writes the owner identity and password verifier together. Setup closes after that record is saved, including after a reboot. Existing CLI-provisioned addresses keep their credentials. Additional addresses can be provisioned with the CLI below. The one-time setup form works with JavaScript disabled.

Use Node.js 24 and npm for the Angular build. Cargo installs the locked web dependencies when needed, builds the production assets, and embeds both plain and compressed files. Run from this directory. Use Git Bash for the certificate helper with the repository's household CA. Set `MINIFRAMEWORK_CA_DIR` when the CA lives elsewhere.

```sh
bash ../../miniframework/tools/certs.sh . homemail
cargo run --release -- add-user alice --generate
cargo run --release -- add-user bob --generate
cargo run --release
```

With `--generate`, account creation prints a random 256-bit password once. Save it in the client. This uses a salted verifier with low verification cost on the board. Omitting the flag prompts for a user-chosen password and applies 600,000 PBKDF2 rounds. A login with that setting took about 43 seconds on the S3. The desktop process uses `.local/` for account verifiers and mail. Set `HOMEMAIL_DATA` to choose another directory. The journal permits one running server. Trust the household CA on each client.

| Service | Desktop | S3 |
|---|---|---|
| Web | https://localhost:8443 | https://homemail.local |
| Thunderbird outgoing server | localhost, port 1465 | homemail.local, port 465 |
| IMAP login | localhost, port 1993 | homemail.local, port 993 |
| POP3 login | localhost, port 1995 | homemail.local, port 995 |

In Thunderbird's outgoing server settings select **SSL/TLS**, **Normal password**, and your short name as username. The username Thunderbird infers at `homemail.local` also works. Configure this outgoing server on a matching identity. Bind addresses on desktop are configurable through `HOMEMAIL_SMTP`, `HOMEMAIL_IMAP`, `HOMEMAIL_POP3`, `HOMEMAIL_HTTP` and `HOMEMAIL_HTTPS`. The default listeners bind to loopback.

For POP in Thunderbird, select **POP3**, **SSL/TLS**, and **Normal password**. Sign in with your usual household name. Enable **Leave messages on server** to keep downloaded messages available in webmail and on other devices. POP retrieves the Inbox. IMAP also syncs folders and tags. A POP session sees the messages present at login. New mail appears on the next check. A successful QUIT commits pending deletions. RSET or a dropped connection cancels them.

## ESP32-S3 N16R8

Run `make firmware`. Wi-Fi comes from `HOMEMAIL_SSID` and `HOMEMAIL_WIFI_PASSWORD`, or else from the household's `mastomini_rs/.env`. [The board guide](../../miniframework/docs/BOARDS.md) covers `make update`, `make undo` and `make probe`. This builds a 16 MiB quad-flash, octal-PSRAM image with a 4 MiB application partition. The firmware embeds its Wi-Fi credentials and TLS key. Keep build artifacts private.

For a fresh board, start with an empty directory for the mail volume. After flashing, open the HTTPS setup form to create the owner. To preload additional addresses, use the CLI in the data directory before generating the volume. Use ESP-IDF's `components/fatfs/wl_fatfsgen.py` with that directory, `--partition_size 0xBF0000 --sector_size 4096 --long_name_support --output_file storage.bin`. Run Python with `-X utf8` on Windows. First installation uses the generated bootloader at 0, partition table at 0x8000, application at 0x10000 and provisioned volume at 0x410000. Verify the chip, MAC, flash capacity and partition layout before writing. Subsequent application updates with this layout write only the application. A failed mount leaves the volume intact and SMTP reports a temporary failure.

## Verification

`cargo test --release` exercises SMTP delivery to two accounts, local recipient enforcement, MIME and wire-size boundaries, mailbox isolation, concurrent expunge and sequence numbers, durable web retries, paginated synchronization, and recovery at every byte boundary of an interrupted second delivery. The journal lock and flush precede the SMTP acknowledgement. SMTP stages DATA on the volume and reads at most one 64 KiB message for MIME validation. The board serves one POP3, one SMTP and three IMAP connections concurrently with HTTPS. When another IMAP client needs a worker, an idle session receives a reconnect notice. A command in progress keeps its connection.

The optional browser integration test starts a disposable desktop volume and creates two isolated browser contexts. After building the release binary and installing Playwright with Chromium, run `python -X utf8 tests/webmail_flow.py` from this directory. Set `HOMEMAIL_BROWSER_CHANNEL=msedge` to use an installed Edge browser. It exercises draft editing, photo retrieval via IMAP, a lost send response, reply, Trash, sign-out and switching accounts on the same device.

Thunderbird 160 account verification has been tested on the S3 with SSL/TLS, Normal Password and a username ending in `@homemail.local`. One cold run took 50.6 seconds from client startup through IMAP verification. A repeat took 5.7 seconds. IMAP and SMTP share a 16-entry in-memory cache of successful credential checks. Each entry depends on the current stored verifier and a fresh boot key. First-time owner setup still performs the full password hash.

## Status light and safe app update

This S3 N16R8 uses the WS2812 on GPIO48. A healthy server spells **Home Mail** in dim green Morse. Amber indicates connection attempts and red indicates trouble. A steady light at boot and short reset flashes come first. Build with `HOMEMAIL_STATUS_LED=off` for boards without the pixel. Never assume the same GPIO on another S3 variant.

The [catalogue](https://homemail.local/.well-known/miniframework) advertises the LED, current status and a health link. The general health check covers the web server. Check the mail volume and the SMTP, IMAP and POP3 listeners separately.

After building with `bash build-s3.sh`, run the following in Git Bash from `homemail` with the correct serial port. Remove `--dry-run` only for an authorized update.

```bash
PYTHONUTF8=1 uv run --project ../../miniframework/tools/boardsafe boardsafe-update --registry boards.py --board s3 --port COM24 --dry-run
```

The updater checks the firmware marker, chip, MAC and partition layout and writes only the application at 0x10000. The 2026-12-20 update verified 2,462,992 bytes. The original owner was still configured, all three TLS mail listeners greeted the client, the web UI loaded and the LED task reported healthy. Physical brightness and wiring require visual confirmation.

## Board-served Post Office

The [catalogue](https://homemail.local/.well-known/miniframework) links to `GET /mail-api/shoji` with the `shoji` relation. Use HTTPS and request JSON. Guests see sign-in instructions. Fusuma uses the existing Home Mail session cookie and account header. Folder links bind the mailbox key and UID validity to the navigation cursor. The server resolves each request against the signed-in owner's folders.

The board lists six messages at a time. Inline plain-text messages up to 8 KiB get an 800-character preview. Open **Full desktop** for larger messages, multipart mail, HTML, attachments and all editing. The [Post Office guide](../../thumbos/docs/board-served.md#home-mail) covers the controls.

The second December 20 app-only update used 2,476,432 bytes of the 4 MiB slot. The S3 retained owner setup and served the website, catalogue, guest view and health check. IMAP, POP3 and SMTP returned their TLS greetings.
