# homemail

Pronounced **Home Mail**. A household member can send a note from Thunderbird on a laptop, open it on a phone, reply, and see the same conversation and mailbox state on a tablet. The household LAN and one ESP32-S3 are sufficient for delivery even when the recipient is offline.

## Application boundary

Keep the Rust package, desktop and ESP-IDF entry points, browser project, board configuration, partition table, build commands and protocol tests under `./apps/homemail/`. Keep this specification and its [sprint plan](sprints.md) in this folder. Give the app its own manifests and build entry point so extracting it means moving one source tree and rebinding its framework dependency.

Use the local miniframework as a dependency for HTTPS, bundled static files, browser sessions and board services. Build the Angular client under `apps/homemail/web/` and serve its compiled assets from the S3. Keep SMTP, IMAP, POP3, MIME handling, account policy and the mailbox store in homemail. The mail listeners use ordinary TLS sockets. All clients share a Rust mailbox store and authenticate with the same household account.

## Clients and delivery

Household members can enter a short name wherever homemail asks for a mailbox. For example, `matt` and `matt@home.local` identify one account with one password and one mailbox history. New accounts use `home.local`. The server resolves existing household test addresses to their stored mailbox identities so earlier mail stays accessible.

| Entry point | Contract |
| --- | --- |
| SMTP submission, implicit TLS on 465 | Authenticate a provisioned household user. Check the envelope sender and visible From against that user's identities. Resolve each envelope recipient against the local directory during RCPT TO. Reject unknown and external recipients. Deliver DATA to the accepted recipients only. The routing table contains household accounts exclusively. |
| IMAP, implicit TLS on 993 | Thunderbird sees private Inbox, Sent, Drafts and Trash folders. Support folder discovery, subscriptions, stable UIDs and UIDVALIDITY, header and partial body fetch, MIME structure, flags, append, search, copy and expunge. Moving to Trash must work with Thunderbird's negotiated capabilities. Serialize changes per mailbox and deliver flag and expunge updates correctly to concurrent readers. |
| POP3, implicit TLS on 995 | Retrieve the authenticated user’s Inbox using stable UIDLs. Freeze message numbers at login. RSET and disconnect discard pending deletions. QUIT durably removes marked Inbox UIDs while preserving copies in other mailboxes. |
| HTTPS on 443 | Serve the bundled client and a same-origin REST API. Use secure HttpOnly sessions and the framework's origin checks. Check ownership on every folder, body, change feed and mutation. Render plain text by default and keep remote message content from loading automatically. |

Use a locally resolvable hostname covered by the household CA certificate. Provision accounts through a local administrative operation, store salted password verifiers, bound concurrent authentication work and document trust setup for Thunderbird and mobile browsers. Connection and handshake budgets cover the mail and HTTPS listeners together. Verify with actual Thunderbird connections on the S3 before fixing these budgets. [Mail TLS conventions](https://www.rfc-editor.org/rfc/rfc8314) · [Thunderbird manual setup](https://support.mozilla.org/en-US/kb/manual-account-configuration)

Aim for Thunderbird interoperability using an IMAP4rev1 baseline. Select a Rust protocol implementation after checking its required command coverage, licensing, allocation behavior and ESP-IDF compilation. A parser alone still requires mailbox semantics. Check advertised capabilities against the corresponding standard as well as testing Thunderbird's normal workflow. Start with polling for changes and enable optional extensions only when implemented. Required IMAP searches and MIME section fetches run on the board with bounded working memory. Browser search, sorting, threading, previews and draft editing run on the device. [IMAP4rev1](https://www.rfc-editor.org/rfc/rfc3501)

## Web sync and Sent ownership

Expose paginated folder summaries, a folder-scoped change cursor covering arrivals, flag changes and removals, authorized raw-message fetch, flag and move operations, and message submission. The initial page carries a snapshot cursor so delivery during pagination cannot disappear between the initial load and incremental sync. An expired cursor triggers a fresh snapshot. Cache summaries, fetched bodies, local drafts and a search index in account-scoped IndexedDB. Clear private caches on sign-out. Show when search covers only downloaded messages.

The browser composes MIME and submits it with a separate recipient envelope and a client-generated retry key. Keep blind recipients out of delivered headers. A successful web submission atomically files the sender's Sent copy. Replaying the same key and payload returns the existing result. Thunderbird files its own Sent copy through IMAP APPEND for an IMAP account. A POP account can keep Sent on the client. Saving a draft or appending to Sent never triggers delivery.

## Limits and persistence

Start with **64 KiB per wire-format message** including headers and transfer encoding, and **24 KiB per decoded attachment**, including inline files. Both are initial settings for measurement. Advertise SMTP SIZE and count actual message bytes after SMTP transparency removal. Apply the same validation to web submission and IMAP APPEND. Stream to bounded staging storage while checking limits, headers, part count and MIME nesting. Reject malformed or unsupported encodings that prevent validation. The browser checks before upload for immediate feedback.

Mount one explicitly selected mail volume, either a dedicated wear-levelled internal flash partition or an SD card. Use the same versioned format on desktop and both S3 volumes. Bind the configuration to the expected volume identity. A missing card or failed mount reports storage unavailable. Formatting requires an explicit provisioning operation.

Store the original MIME bytes once per delivery and reference them from each recipient mailbox. Persist folder membership, per-folder UIDs, flags and a monotonic change sequence in a recoverable journal. Publish all accepted recipients in one transaction after the body is durable. Acknowledge only after the commit is durable. Recovery discards incomplete transactions and reclaims orphan bodies. Reclaim delivered bytes only after the last mailbox reference is gone. Persist UID allocation across restart and compaction. Keep mailbox indexes paged on disk and checkpoint the journal to bound replay time on a gigabyte card.

Reserve space for metadata, recovery and reclamation before accepting writes. On exhaustion return a temporary SMTP storage failure or an explicit IMAP/HTTP failure and preserve existing readable mail. Measure usable mail capacity after firmware, filesystem and reserve overhead on the actual board.

## Local design references

- Mailpit separates message listings from message detail. Use that split to make inbox refresh independent of attachment size. [List handler](../../../../REFERENCE/mailpit/server/apiv1/messages.go) · [Message handler](../../../../REFERENCE/mailpit/server/apiv1/message.go)
- The framework supplies desktop and board web serving. The issue tracker provides examples of journal recovery and a flash mount. Mail durability and mount-failure behavior follow the rules above. [Framework](../../../miniframework/README.md) · [Journal](../../../miniframework/apps/issue_tracker/src/store.rs) · [Flash mount](../../../miniframework/apps/issue_tracker/src/bin/esp32.rs)
