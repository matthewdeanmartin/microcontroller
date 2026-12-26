# Accounts, webmail and mail clients

## Household webmail

Open the board’s HTTPS home page and sign in with a household name or address. Compose a message or reply on a phone or tablet. **Save draft** makes the draft available in Thunderbird. While typing, edits also stay on the current device. Attachments are limited to 24 KiB each and the entire encoded message to 64 KiB. A send interrupted after delivery can be retried using the same saved request.

The Angular client keeps downloaded mail in account-scoped IndexedDB, groups conversations, searches cached text and displays plain text. Remote images are never loaded from a message. Signing out clears the local mail cache. The Rust API and IMAP share the same mailbox state. Expunging removes access to a message from that folder. The space it used is not reclaimed yet.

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
