# Neonleaf API and hardware notes

## REST

New paired JSON actions under /api/v1 are meta, style, chapters, contents, cover, image, calendar, goals, export and font. The state response lists all available field labels, values and selected indices. The control action chapter uses a zero-based chapter number. Export uses the book ID and a UTF-8 byte offset and returns hex chunks. Covers are 80 × 112 RGB332.

Use the catalogue at `/.well-known/miniframework`, health at `/.well-known/ops/health` and Shoji at `/api/v1/shoji`. All write operations use JSON. POST `/api/v1/login` with a string field `code`, optional boolean `remember` (default false for API clients) and optional `device` label to get the session cookie, or use the owner token in the Authorization bearer header. The private owner token stays in .local on the original workstation. Only the hash is compiled into firmware. `make pair` requests a code as owner.

| Resource | Meaning |
| --- | --- |
| GET /api/v1/state | Shelf, current page lines, active ID, storage, theme, size and panel counters |
| POST /api/v1/control | Field action is open, next, back, goto, shelf, theme, size, clock or delete. Use n for ID or one-based page number. |
| POST /api/v1/import | Send title, text, offset in UTF-8 bytes and boolean finish. Begin at zero. Echo the returned upload ID and offset for subsequent chunks. Keep each JSON body under 24 KiB. |
| POST /api/v1/logout | End this client session and revoke its remembered credential |
| POST /api/v1/revoke | Owner only. Clear all remembered and temporary sessions and cancel the pending code. |

## Development

`make check` runs host tests, Clippy and Chromium against a temporary simulator. `TEST_SHOJI=1 make ui-test` also runs the real Shoji parser against loopback. `make firmware` builds for Xtensa with ESP-IDF 5.5.3. `make deploy` verifies the USB identity, flash security settings, original backup, partition table and boot selection before updating only the active application.

The panel runs independently of association. It polls the CST816D at address 0x15 over GPIO48/47 and writes RGB565 over SPI to the ST7789 on GPIO38/39/42/45 with backlight on GPIO1. GPIO0 is left alone. The 153,600-byte frame and active text use PSRAM. The reader redraws on view changes and while the tide clock is active.

See [Waveshare’s schematics and examples](https://docs.waveshare.com/ESP32-S3-Touch-LCD-2/Resources-And-Documents) and [the board record](../../../boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md).

## Waterline calibration

The portrait clock uses the QMI8658 Y axis for side-to-side tilt. With the top edge level, measured readings were about +7,900 on X and +30 to +402 on Y. Lowering the right edge gave −4,685 on Y. The water climbs the lowered side. A 580-count dead band covers the upright and tabletop offsets, with pitch compensation and damped motion beyond it.
