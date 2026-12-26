# How Home Mail works and is tested

## Verification

`cargo test --release` exercises SMTP delivery to two accounts, local recipient enforcement, MIME and wire-size boundaries, mailbox isolation, concurrent expunge and sequence numbers, durable web retries, paginated synchronization, and recovery at every byte boundary of an interrupted second delivery. The journal lock and flush precede the SMTP acknowledgement. SMTP stages DATA on the volume and reads at most one 64 KiB message for MIME validation. The board serves one POP3, one SMTP and three IMAP connections concurrently with HTTPS. When another IMAP client needs a worker, an idle session receives a reconnect notice. A command in progress keeps its connection.

The optional browser integration test starts a disposable desktop volume and creates two isolated browser contexts. After building the release binary and installing Playwright with Chromium, run `python -X utf8 tests/webmail_flow.py` from this directory. Set `HOMEMAIL_BROWSER_CHANNEL=msedge` to use an installed Edge browser. It exercises draft editing, photo retrieval via IMAP, a lost send response, reply, Trash, sign-out and switching accounts on the same device.

IMAP and SMTP share a 16-entry in-memory cache of successful credential checks. Each entry depends on the current stored verifier and a fresh boot key. First-time owner setup still performs the full password hash.

## Status light and safe app update

This S3 N16R8 uses the WS2812 on GPIO48. A healthy server spells **Home Mail** in dim green Morse. Amber indicates connection attempts and red indicates trouble. A steady light at boot and short reset flashes come first. Build with `HOMEMAIL_STATUS_LED=off` for boards without the pixel. Never assume the same GPIO on another S3 variant.

The [catalogue](https://homemail.local/.well-known/miniframework) advertises the LED, current status and a health link. The general health check covers the web server. Check the mail volume and the SMTP, IMAP and POP3 listeners separately.

After building with `bash build-s3.sh`, run the following in Git Bash from `homemail` with the correct serial port. Remove `--dry-run` only for an authorized update.

```bash
PYTHONUTF8=1 uv run --project ../../miniframework/tools/boardsafe boardsafe-update --registry boards.py --board s3 --port COM24 --dry-run
```

The updater checks the firmware marker, chip, MAC and partition layout and writes only the application at 0x10000.

## Board-served Post Office

The [catalogue](https://homemail.local/.well-known/miniframework) links to `GET /mail-api/shoji` with the `shoji` relation. Use HTTPS and request JSON. Guests see sign-in instructions. Fusuma uses the existing Home Mail session cookie and account header. Folder links bind the mailbox key and UID validity to the navigation cursor. The server resolves each request against the signed-in owner's folders.

The board lists six messages at a time. Inline plain-text messages up to 8 KiB get an 800-character preview. Open **Full desktop** for larger messages, multipart mail, HTML, attachments and all editing. The [Post Office guide](../../../thumbos/docs/board-served.md#home-mail) covers the controls.
