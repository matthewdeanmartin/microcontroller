# Operations and trust

## Hardware

This board is the ESP32-P4 v3.2 on CH343 adapter 5CF7153817, initially COM15. Its P4 MAC is e8:f6:0a:e8:1d:6e. The boot log registered 32 MiB PSRAM. A C6 companion supplies Wi-Fi. The board has 32 MiB flash. Chonkster uses a different adapter and MAC.

The original complete 32 MiB image matched the existing verified Chonkster factory backup by esptool digest on 2026-12-20. The comparison was repeated before installation. No second image was retained. The recovery copy remains in thumbos/.local/backups/80f1b2d7260e-original.bin. Its SHA-256 is c2d4ac0f25246b053d4d25f62580578a5f2b2a37002f7cda7a9d3a548702fde0.

The original v1 table put the application at 0x700000. The Ears layout uses the previous gap below it, placing the application at 0x10000 (0x3f0000 bytes) and ESP-SR models at 0x400000 (0x300000 bytes). The bootloader at 0x2000, partition table at 0x8000, NVS at 0x1000000 and 14 MiB wear-levelled FAT at 0x1200000 keep their addresses. No removable card is mounted or formatted. A failed mount stops startup.

For the one-time upgrade from v1, build first then use `python -X utf8 scripts/deploy.py --add-ears` in this directory. This verifies the original partition table, stages and verifies the new app and models, then switches the table. Do not interrupt power during this operation. The original v1 app remains in place. Only on a migrated v1 board with that old image still intact, `--rollback-ears` can reselect it. This is a manual rollback. Avoid using this on a fresh installation. The table switch itself is not power-loss atomic. `make update` writes just the new app. Use `--replace-models` only for a deliberate model upgrade.

Use `make firmware` for a build. The local Windows layout matches Chonkster's ESP-IDF 5.5.3 installation and uses C:/tku as the target directory. Firmware builds use the existing household CA and read TSUKU_WIFI_SSID and TSUKU_WIFI_PASSWORD or the existing household environment file. All certificates, private keys, images and credentials stay ignored. `make update PORT=COM15` verifies the MAC and partition layout, saves the running application on this PC and writes only the new one. `make undo PORT=COM15` puts the saved one back. `make relayout PORT=COM15` once adds a place for crash reports. `make install` is for the exact verified factory image and refuses an upgraded board. Keep .local/owner private and backed up separately before moving the checkout. A different owner digest requires a deliberate new app deployment. Device flash is unencrypted and physical possession is outside the isolation model.

## Authority

The initial PC has a random 256-bit bearer credential in .local/owner. Firmware contains its SHA-256 digest. The simulator has a distinct credential. This is a first step toward machine roles. It relies on workstation file permissions and the local TLS certificate, with no hardware attestation or managed key rotation. A paired client may read and write both workspaces, edit the shared profile, run approved tools and spend within an armed limit. Only the workstation can issue codes, revoke all sessions, change peer grants or set the provider key. Credentials never appear in tool arguments. A code has five attempts and expires after three minutes.

A trusted peer is a lowercase single DNS label. The board constructs the full URL itself, verifies household TLS, rejects redirects, reads at most 16 KiB and extracts only bounded status identifiers or catalogue relation names. It never executes a discovered link. Trusting a peer authorizes these two reads only. The same read tools work for each service. Additions require one owner grant per service. Automatic mDNS onboarding is future work.

The model can only request registered actions. It has no interpreter, command execution, filesystem API, arbitrary remote address, plan editor, deployment tool or external message tool. A provider necessarily receives the user text and selected context for an authorized request. Data returned by allowed tools may affect model text. The owner must decide whether to make that disclosure. This boundary limits ordinary model actions. It is not a guarantee against compromised firmware, a stolen session, flaws in the runtime or other physical or software attacks.

## Persistence and budgets

Two alternating snapshots carry sequence numbers and digests. A write is flushed and read back before acceptance. Startup selects the newest valid snapshot and refuses two unreadable copies. An interrupted in-flight job is not resumed. An unanswered cloud request keeps its reservation. Exercise the restore procedure before relying on this as the sole copy of personal information.

For each workspace the current rolling limits are 64 memories, 24 inbox messages, 16 audit entries and 40 conversation or draft entries. Long entries are shortened on Unicode boundaries. Ranked search favors exact phrases, coverage of query terms and recency. The journal is a bounded notebook. It has no embeddings or archive. Reminder times are Unix seconds, with fixed intervals of one hour to one year and at most 24 pending tasks. Repeats preserve phase. A missed series becomes one inbox result. A reminder and its next occurrence are committed together. A synchronized clock is needed for new deadlines and billed calls.

A fresh install starts with OpenRouter locked. The owner can save a credential in NVS namespace `tsuku`, entry `provider`. The setting `persist: true` stores and verifies the key. A temporary replacement or an empty key removes the saved entry. The command `make lock` disables use and deletes the entry. Flash deletion cannot guarantee erasure of old physical copies. Rotate a compromised key at the provider. The key is excluded from the journal, API replies, tool registry, and model inputs. The router adds the authorization header only when it sends the provider request. The board does not automatically run a paid task at boot. Session cookies still need a fresh pairing after a restart.

The model choices are the earlier household candidates Gemma 4 26B A4B, Gemma 4 31B and Mistral Small 3.2. The [synthetic agent trials](../spec/model-trials.md) selected Gemma 4 31B. Agent tool use is different from writing a Mastodon post. The first annual allowance is $1 for this device, separate from Mastobots. There is no automatic refill of a run. Maximums are four calls, 320 response tokens per call, 9,500 serialized input bytes, and $0.01 in client-side reservations per run. The runtime checks a 60-second deadline between steps. Socket timeouts can extend a running step. Price routing requests no per-call fee and at most $0.30 and $1 per million input and output tokens. The ledger reconciles usage.cost and retains conservative reservations when answers disappear. Failed storage blocks paid requests. Limits are based on provider reporting and local state. Use a dedicated account-side limit to cap shared or externally incurred costs.

## Optional room voice

The owner provisions a private IPv4 address and a speech-only bearer key via `POST /api/v1/voice-key`. Run `python -X utf8 apps/kotodama/tsuku.py connect` from the repository root. The key lives in unencrypted board credential storage and can be recovered with physical access. Use `disconnect` to remove it and rotate the server token if the board is lost.

Paired users may submit a single line of up to 240 characters via `POST /api/v1/speak`. The board verifies the household CA and destination name or IP, forbids redirects and accepts no URL from this request. Neither endpoint is an agent tool. See the [service guide](../../kotodama/README.md) for quiet hours and delivery limits.

## REST surface

The guest screen is GET /api/v1/shoji. The catalogue and health are at /.well-known/miniframework and /.well-known/ops/health. The browser uses the following versioned routes.

| Path under /api/v1 | Method | Contents |
| --- | --- | --- |
| pair, revoke | POST | Owner-only one-use code issuance and full revocation |
| login, logout | POST | Exchange a code for an HttpOnly session, or invalidate it |
| peers, key | POST | Owner-only allowlist and provider credential, optional persist flag |
| state, search | GET | Select scope personal or ops and optional search term q |
| memory, profile | POST | Explicit memory or owner-authored soul and model |
| run | POST | Submit scope, mode, text, optional steps and explicit cloud consent |
| gallary | POST | Workspace scope, recipe ID, input if required and cloud consent when billed |
| runs | GET | Most recent receipt in this scope, or one by id |
| schedule, cancel | POST | Add a reminder, review or watch, or remove its ID |

Both `run` and `gallary` accept a client-generated `request_id` of 32 hex digits. A 202 response returns the canonical ID and phase. Query `GET /api/v1/runs?scope=ops&id=…` while the engine is busy. Possible phases are queued, running, completed, failed and interrupted. The state response includes the latest receipt and the tasks available in that workspace.

The most recent 16 receipts across both workspaces survive a restart once work starts. Retrying an identical job with the same ID returns the existing receipt. A different job using that ID gets 409. Identical requests made while a job is active share the active ID. A different active job gives 409. After eviction or when using a fresh ID for a completed job, another submission can run and incur charges again.

The queue itself is in RAM. The worker commits the start before calling tools, then saves the outcome with the journal. Losing power between those commits marks the task interrupted on startup. Inspect the ledger and journal before deciding whether to run it again. An HTTP timeout alone cannot establish the outcome. The browser only polls the receipt on lost replies and never automatically resubmits a task.
