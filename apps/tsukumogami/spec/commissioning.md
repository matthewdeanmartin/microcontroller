# Commissioning • 20 December 2026

The new board is the ESP32-P4 on COM15 with CH343 serial 5CF7153817. The P4 MAC is e8:f6:0a:e8:1d:6e. The C6 network interface visible to Shoji is dc:1e:d5:8e:c8:f8. The initial DHCP address was 192.168.1.174. Use https://tsuku.local/ for the service.

- Verified the full factory image against the single existing backup and the checked-in partition layout against the ESP-IDF build. Installation verified writes for the bootloader, table, application and initial storage. The three subsequent updates wrote the app partition alone.
- The final application measured 1,967,472 bytes. SHA-256 `67968e99addde8e5c4c2b3f97891a5772b1eb682678701798af3ee5847b1897f`.
- The P4 executed a three-node clock and arithmetic workflow with a join, then a separate household check. It received health OK from both Mastomini and Mastomini Bots. A one-shot commissioning reminder arrived in the operations inbox. The checks and delivery persisted across the app updates. These entries remain in Operations. No synthetic notes were added to Personal.
- Final board health was OK. It reported 305,023 free internal bytes and a 200,704-byte largest block in a single sample. Those figures do not measure peak inference memory.
- Passed 13 Rust runtime tests, desktop smoke and restart checks, a Chromium simulator test including a 375-pixel viewport and two live Shoji discovery and screen tests. Chromium used the real household certificate to load the board's gzip bundle, pair, read saved work and sign out with zero JavaScript errors.
- Both scripted suites passed. The authorized [paid comparison](model-trials.md) cost $0.002312541 across 80 requests on synthetic inputs from the PC.
- Three board checks used five provider requests. Gemma 26B calculated 391. After the final update, Gemma 31B selected the calculator and returned 29. A guided graph joined two arithmetic results in one model step and returned 391, 29. Board spending was $0.000190387 with no pending reservations. Combined spending for this project was $0.002502928.
- Verified that the device retained the old spend across reboot and cleared the volatile key. Re-armed it with the owner's permission. The last probe showed health OK, snapshot 9, Gemma 31B selected and the key present in RAM. Use make lock to disable provider access.

The first live deployment uses the settings and guardrails documented in [operations](../docs/operations.md). No commits or external posts were made during commissioning.

## Persistent provider and Gallary update • 20 December 2026

The app-only update verified SHA-256 `df3306375b2d57ffeab270beb0ce439a0b1f7c8034f957a0902600a04ed7977e` (2,017,600 bytes). The owner approved storing the household key on this P4. After saving it over pinned HTTPS and hard resetting COM15, the board reported armed and persistent with the same journal snapshot 11, five calls and $0.000190387 in the meter. The credential was absent from the returned state.

All 16 host tests, the restart smoke test, browser regression and both live Shoji public-screen checks passed. Authenticated Shoji screens included the Gallary and its task forms. A double-click in the live browser sent one inventory request. The narrow layout fit 375 CSS pixels. A synthetic pantry workflow reported queued, waiting for OpenRouter, then completed. Replaying its ID returned the same result, with one new provider call costing $0.000051634 and zero pending reservations. No personal journal data was used as model input for that check.

## Ears integration on December 20

The COM15 upgrade staged a 3,271,744-byte application and a 3,052,231-byte speech model file before switching the partition table. The previous application remains at 0x700000. Authenticated HTTPS checks before and after the switch reported snapshot 17, healthy status, the key still armed, and working browser and Shoji endpoints.

Windows speech through the PC speaker triggered WAKE, TIME and then a confirmed USB mute. Repeated starts and stops worked. Stopping the heartbeat closed the microphone in 10.16 seconds. The desktop received a test notice with the microphone muted. Ten host signal tests and the on-board synthetic detector check passed. These tests do not establish performance with any real smoke alarm. Gmail routing was tested with a mock transport. The address and any credentials remain local.

The separate COM18 prototype board was restored and all 32 MiB verified against its factory image. Its serial adapter is excluded from the Tsuku panel.

## Latest framework • 26 December 2026

App-only update over COM15, app and framework `1e30770087`, 3,296,000 bytes. The first attempts stopped before writing: this P4 revision (3.2)
does not answer a second esptool connection without a reset, so `boards.py` now sets `between='default_reset'`. Snapshot 18 and the armed
provider key survived, and `make check-tsuku` and `make probe` passed. The board still has the layout without a coredump partition.
