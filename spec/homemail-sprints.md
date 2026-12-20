# homemail sprints

Each sprint ends with an observable result on the path to the [household mail service](homemail.md). Keep fixtures and fault injection in the test harness. Use the shipping application name, storage layout and entry points from the first sprint. Each sprint handoff names the next sprint and its objective.

### Implementation evidence, 22 November 2026

The [Rust package and setup instructions](../homemail/README.md) cover sprints 1 and 2. Thunderbird 160.0 submitted a message to two local recipients over implicit TLS on desktop and on the ESP32-S3. The desktop journal contained both envelope recipients and one body. SMTP advertised SIZE 65536 and AUTH PLAIN. The IMAP implementation now authenticates users and exposes account-private folders, message fetch, flag updates and APPEND for Thunderbird Sent copies. Sprints 3 and 4 subsequently added copy, move, expunge, folder management and shared web mailbox operations. The MIT/Apache-licensed imap-codec parser cross-compiles for Xtensa and decodes representative list, select, search, fetch, store, copy, append and expunge commands in tests.

The S3 has 16 MiB flash and 8 MiB PSRAM. Its application image is 1,914,944 bytes in a 4 MiB slot. A laptop drove simultaneous SMTP, IMAP and HTTPS sessions. During bring-up the internal heap low-water mark was 137,915 bytes, the largest free internal block sampled was 67,584 bytes and the PSRAM low-water mark was 7,947,524 bytes. Sampled stack headroom was 25,268 bytes on the main task, 21,636 on the framework TLS worker and 44,624 on the SMTP worker. These are observations on this board. One fresh web TLS handshake exceeded a five-second client deadline during a password login. The setup page was checked over strict TLS with browser gzip negotiation. The physical-phone check awaits confirmation.

On the S3, Thunderbird 160 signed into a test account, waited 125 seconds, sent over SMTP, saved the Sent copy over IMAP and retrieved the subject and full body from both Inbox and Sent. A separate two-account test retrieved the original bytes from the recipient's Inbox and found older deliveries written by the previous firmware. Firmware installation updated only the application partition.

Sprint 2's desktop tests cover exact and one-byte-over message and attachment sizes, dot unstuffing, external-recipient rejection, recovery after oversized DATA, and every possible truncated suffix of a second delivery record. Committed data survives reopening and incomplete deliveries disappear as a unit. Physical power-cut qualification and SD operation belong to the storage qualification sprint.

## 1. Establish Thunderbird and S3 feasibility

- Create the standalone-shaped Rust package and desktop/S3 entry points. Serve a bundled page with miniframework. Evaluate IMAP and SMTP components using real Thunderbird setup and representative commands.
- Cross-compile the selected dependencies. Run TLS listeners alongside HTTPS on the S3. Connect Thunderbird while a phone loads the page and measure firmware size, internal heap low-water mark, largest free block, stack headroom and simultaneous sockets.
- **Exit:** record the Thunderbird version, manual settings, negotiated capabilities, board configuration and measured resource budget. Confirm the selected IMAP approach supports the required mailbox operations before committing to its storage interface.

## 2. Deliver local mail durably on desktop

- Implement account provisioning, shared delivery validation, versioned message storage and atomic multi-recipient journal commits. Add authenticated SMTP and the proposed message limits.
- **Exit:** send one message to two local accounts and reject an external address during RCPT. Check exact-limit and one-byte-over cases for encoded messages and decoded attachments. Interrupt each write stage and reopen the store. Acknowledged deliveries survive, each committed delivery reaches all accepted recipients, and uncommitted data stays invisible.

## 3. Make Thunderbird a daily-use client

- Implement the IMAP folder and message operations against the durable store. Exercise Thunderbird's default Sent filing, draft replacement, read flags, Trash, expunge, reconnect and offline resynchronization. Verify partial fetches and concurrent sequence-number changes.
- **Exit:** two real Thunderbird accounts exchange a message with a small attachment. Each sender sees one Sent copy. A second session observes flag changes and deletion, a restart preserves UIDs, and account B cannot fetch account A's private messages by guessing identifiers.

## 4. Ship the web mailbox

- Build responsive inbox, reader, composer and reply views under the app's web directory. Implement summaries, cursor sync, raw-body retrieval and idempotent submission through the shared Rust operations. Index and render downloaded messages on the client.
- **Exit:** a phone replies to a Thunderbird message and a tablet sees the reply. Read flags and moves agree across IMAP and web. Reopening an unchanged inbox fetches zero message bodies. A lost HTTP response followed by a retry yields one delivery and one Sent copy. Check sign-out and account switching on one device.

### Sprint 3 and 4 verification

The S3 and desktop use the same Rust journal and mailbox index. On recovery they read existing HM01 deliveries and apply ordered changes. Moves, draft replacement and retryable web submissions each publish a single checksummed transaction. Browser submissions include the Sent reference in the delivery transaction. Thunderbird continues to file its own Sent copy.

Two isolated mobile-sized browser sessions exercised draft saving, a photo attachment, interrupted send and retry, reply, move to Trash and sign-out on the board. The recipient and Sent each contained one copy after the lost response. IMAP fetched the photo bytes independently. The browser caches summaries and fetched bodies in IndexedDB and renders messages on the device. The automated phone and tablet checks used browser emulation.

Thunderbird 160 opened a web draft with a photo, edited it in the compose window, sent it to a second Thunderbird account and filed one Sent copy on the S3. The original draft disappeared from the active Drafts list. A phone-sized browser opened that Thunderbird message and replied with a 24 KiB attachment. A tablet-sized browser downloaded the exact bytes and marked the message unread. A separate reboot test verified UIDVALIDITY, UIDNEXT and the surviving message’s UID and contents after an expunge.

The firmware image measured 2,390,672 bytes in the 4 MiB application slot. It has three IMAP workers. During a saturated connection test a fourth TLS client obtained a worker in 1.95 seconds while another client completed an in-progress APPEND. The server yields idle cached sessions under contention. The application partition was the only partition flashed.

The release tests cover account isolation, sequence numbers across a concurrent expunge, custom folder lifecycle, persisted idempotency keys and changes racing with a paginated snapshot. The index currently lives in RAM and the journal retains expunged bytes. Large-volume paging, compaction, full-media behavior and SD qualification remain in the storage qualification sprint.

## 5. Close the Thunderbird IMAP gaps

Audit the advertised IMAP4rev1 baseline against command semantics and Thunderbird traces. Prioritize nested folders for yearly archives, persistent message keywords for Thunderbird tags, IDLE for prompt arrival notifications, and UIDPLUS for identifying appended or copied messages and expunging selected UIDs. Exercise folder discovery in a non-English profile. Evaluate CONDSTORE and QRESYNC after measuring reconnect traffic. Advertise each extension only when its behavior passes the protocol and client tests.

**Acceptance.** Tag a message on one laptop and see it on another. Archive a thread into a year folder, deliver a new message while Thunderbird is idle, then reconnect after offline moves and deletions. Verify stable identifiers and measure how long a fourth client waits while other clients are idle.

**Implementation and verification.** French Thunderbird 161 and English Thunderbird 160 used separate profiles for the same account against both the desktop build and the flashed household ESP32-S3. The French client tagged a message and moved it into a year folder while the English client was offline. After reconnect, the English client found the tag on destination UID 1 and the newly arrived source UID 3. The two old source UIDs were gone. A second desktop run moved a two-message thread together and verified both destination UIDs and the shared tag on its first message. The Rust tests also reopen the journal and verify keywords, hierarchy wildcard matching, case-sensitive modified UTF-7, COPYUID ordering and selective expunge. Folder rename preserves the journal key.

**Live notifications and connection pressure.** French Thunderbird entered IDLE on the desktop Inbox and downloaded an arrival without a manual refresh. A separate TLS probe with three occupied IMAP workers measured 2.00 seconds on desktop and 6.55 seconds on the S3 from starting APPEND until the idle reader received EXISTS. A fourth client authenticated and selected the mailbox in 2.01 seconds on desktop and 12.02 seconds on the S3. These are single end-to-end observations with a warmed account. Run the probe with a test account using `python -X utf8 tests/imap_idle.py homemail.local alice` from the app directory.

**Reconnect cost.** In the two-message source mailbox, Thunderbird issued one full-range flags fetch after reconnect, then fetched headers and the body only for the new UID. First opening the year folder issued the same three fetches for its archived message. In the thread run the source had one surviving UID at reconnect. The full flags response took 46 IMAP bytes including its tagged completion and CRLF, before TLS framing. Defer CONDSTORE and QRESYNC until a larger SD-backed mailbox benchmark shows the full flags scan is a bottleneck. This trace establishes the command count for a small mailbox. Recent-message session tracking and renaming the reserved Inbox are still gaps in general IMAP4rev1 conformance.

## 6. Add POP3 retrieval for clients configured for POP

Add an authenticated, implicit-TLS POP3 listener on port 995. Serve the same user's Inbox and original messages. Support stable UIDL values, LIST, RETR, TOP, DELE, RSET and the transaction/update states. Coordinate the POP maildrop snapshot with concurrent IMAP and web changes.

**Acceptance.** Configure a fresh Thunderbird POP profile, enable “Leave messages on server,” and check twice across a board restart. Each message downloads once. A dropped connection or RSET cancels pending deletions. A successful QUIT publishes confirmed deletions to IMAP and web. Other accounts retain their copies.

**Implementation.** The dedicated POP3 TLS worker takes a compact snapshot of Inbox UIDs, message locations and transfer sizes at login. RETR and TOP read one message at a time. Each UIDL derives from the durable Inbox UID. QUIT applies all marked UIDs in one journal record. IMAP moves, deliveries and browser reads can proceed throughout a POP session. [POP3 commands and states](https://www.rfc-editor.org/rfc/rfc1939) · [Capability discovery](https://www.rfc-editor.org/rfc/rfc2449)

**Verified on desktop and the household S3.** A fresh Thunderbird 160 POP profile kept messages on the server. One message arrived before restart, one after. Two subsequent checks left one local copy of each and the first UIDL remained stable. A wire client verified header-only TOP, dot transparency, RSET and disconnect rollback. During a POP session, IMAP moved one message and delivered another. POP could finish reading its snapshot, and QUIT removed only the intended Inbox copy. Both IMAP and the web raw-message endpoint reflected the committed deletion. Rust tests also cover separate recipients, journal reopen and a write failure partway through RETR with DELE pending.

**Weak Wi-Fi.** Home Mail starts the S3 mail workers while miniframework joins and retries Wi-Fi in the background. The POP socket uses TCP keepalive after 60 idle seconds with four 15-second probes to release its worker when a peer disappears. A reachable, idle peer can keep its session for ten minutes. On one cold boot of the final image the board reported Wi-Fi up at 250 seconds. A subsequent TLS login, UIDL listing and RETR succeeded.

## 7. Sync household contacts with CardDAV

Expose a household address book through authenticated HTTPS, using the existing hostname and account credentials. Start with household directory entries for composing mail. Give shared entries a defined editor and ownership policy before enabling edits. Support vCard retrieval, discovery and conditional updates for editable entries. Creating a contact never provisions a mailbox.

**Acceptance.** Add the address book to two fresh Thunderbird profiles, find a family member by display name while composing, update an authorized contact, and verify that the second device sees it. A stale edit must preserve the newer version.

## 8. Qualify both S3 storage modes

- Run the same workflow against onboard flash and SD. Exercise full storage, absent or swapped SD, concurrent mail and HTTPS traffic, checkpoint interruption and power loss during delivery and expunge. Fill an SD test volume with enough small messages to measure index scaling.
- **Exit:** with WAN disconnected, Thunderbird and the phone exchange mail on each backend. Verify acknowledged messages after physical power cuts. Record usable capacity, cold boot time, first inbox page latency, peak internal memory and connection behavior for each volume. Set shipping limits from those results and document account creation, CA trust and client setup under `homemail/`.

## Future work

- [ ] Defer backup and tested restore until after mail-client compatibility work.
- [ ] Consider CalDAV if the household wants a shared calendar and tasks.

- [ ] Support an optional household-owned external domain for mailbox addresses. Keep short names working and local delivery available without a domain purchase or internet connection.
- [ ] Stretch goal: optional single sign-on with two-factor authentication.
