# Neonleaf

A pocket library for the Waveshare ESP32-S3-Touch-LCD-2. Two original short stories and a guide are on the commissioned reader. Platform Twelve and the guide are compiled into the app. The Rain Office was loaded over USB. Wi-Fi is optional for reading.

![Factory shelf](docs/shelf.png) ![Night reading](docs/night.png) ![Large print on paper](docs/paper.png)

These previews are the renderer's 240 × 320 frames from the simulator.

## Honya on Windows

Connect the two-inch reader to the owner PC with a USB **data** cable. In Git Bash at the repository root run

~~~bash
make -C apps/neonleaf honya
~~~

This starts the local helper and opens a linked browser. Running the same command again reopens the console. A new foreground server stops with Ctrl+C. The reader stays usable when the helper closes. **Sync** reconnects after unplugging. If the browser was locked, use the command again. The owner PC needs the original ignored owner file, Python, Git Bash, Make and uv. The first run downloads the Python dependencies. No firmware build is needed to use Honya.

**USB** is the default transport. Both the launcher and the loader verify the USB serial number. The PC sets the reader clock during sync. The board stores a hash of the owner key, checks the owner credential for each USB library message, and uses an interrupt-driven serial buffer so transfers can run while the display animates. Use a trusted cable and workstation. The USB protocol itself is unencrypted.

The Windows service binds only 127.0.0.1 on port 3189. A local launch secret goes in a URL fragment, then session storage. Lock closes access in that tab. The helper fetches public books and extracts public HTTPS articles with [Readability](https://pypi.org/project/readability-lxml/). It rejects private destinations and rechecks redirects. It only returns the extracted text to the browser. Sites requiring accounts, scripts or paywalls may need manual import. The Windows PC needs internet access for new downloads. The reader needs only USB.

- **Honya** searches a weekly local copy of [Project Gutenberg's catalog](https://www.gutenberg.org/ebooks/offline_catalogs.html) and [Standard Ebooks’ public new releases](https://standardebooks.org/feeds/atom/new-releases). The latter is a selection. Check the publisher page for rights in your location. A download transfers the full book. **Surprise me** uses the selected language and search filters.
- **Import** accepts UTF-8, Markdown and DRM-free EPUB. Text and Markdown use chapter headings. EPUB follows spine order and uses section headings. Books over 1.5 MB automatically split at sections when possible. A longer section splits near a paragraph or word boundary. Repeated imports check normalized text with case, whitespace and punctuation removed. Keep originals on Windows for future conversions.
- **Library** switches between covers and list view. Filter by title, author, collection or reading state. **Details** edits metadata, comma-separated tags, covers and an optional book-specific display profile. Mark a book finished here. Actual stored covers, including uploaded PNG or JPEG images, count for the screensaver. Lettered placeholders do not.
- **Settings** is the default profile. Download the additional Andika and Alegreya font packs from Windows using Install. These are checked against the firmware build before activation. Each installed pack survives a restart.
- **Reading log** tracks foreground forward turns lasting 2–240 seconds. The reading-time estimate starts at 200 words per minute, then uses observed reading speed. Heatmap and goals use US Eastern dates when synchronized. Undated reading stays undated. Annual finishes and per-title stats refer to the current shelf. The calendar stores up to 730 active days. CSV is available from the report.
- **Backups** writes timestamped, unencrypted JSON in the Windows user’s Documents/Neonleaf folder. It includes text, compact covers, chapter positions, metadata, profiles, current positions, goals and reading stats. The two built-in texts come from firmware. No credentials are included. Avoid turning pages during a backup. Restore imports missing titles, updates matching titles and preferences, merges daily totals by maximum, and leaves unrelated titles in place. Restore needs enough shelf slots, storage and the original SD card for existing card entries. It runs one title at a time and can be repeated after an interruption.

### Three ways to connect

| Honya connection | Git Bash at repository root | Use it when |
|---|---|---|
| USB cable | `make -C apps/neonleaf honya` | At the desk or anywhere without Wi-Fi coverage |
| Home Wi-Fi | `make -C apps/neonleaf honya-wifi` | Reader on power near the router, computer on the same LAN |
| Reader hotspot | `make -C apps/neonleaf honya-direct` | After joining the temporary network shown on the two-inch display |

You can also switch in the Honya header. Each browser tab selects its connection independently. A failed wireless request stays on the selected connection. To retry, use Sync. Home Wi-Fi uses neonleaf.local by default. If discovery fails, enter the IPv4 address on the reader's Connect screen and press Sync. The helper still verifies the exact device certificate. The NEONLEAF_IP environment variable also works. Check that the network allows clients to reach each other.

**Temporary hotspot.** On the shelf tap Connect, then Start hotspot. The reader pauses its home Wi-Fi connection and offers Neonleaf-CE28 for 15 minutes with a new random WPA2 password. Join using the password on the display. Stay connected if the phone reports no internet. Open https://192.168.4.1/ on a device that trusts the household CA, or choose Reader hotspot in Honya. The six-digit browser code and the Wi-Fi password serve different purposes. After three minutes, tap Connect again for a fresh code. Tap Connect → Stop hotspot to go back early. When power is removed, the temporary network goes away. There is no internet forwarding. A laptop with only one Wi-Fi adapter may need to download books before joining. USB and home Wi-Fi can keep the PC online while it transfers books.

Direct access at https://neonleaf.local/ or the hotspot address uses the board-hosted website for local imports, shelf controls, settings and reports. Catalog downloads, article extraction and Windows backup actions require Honya on the owner PC. The HTTPS leaf certificate covers neonleaf.local and the hotspot IP, signed by the same household CA.

### Reading personas

Open **Settings → Presets** on the screen and tap a name to apply it immediately. In Honya choose **Settings**, a preset, then **Save settings**. Fine-tune any controls before saving. A check mark identifies an exact match. Shoji has a Presets tab as well. To set a different profile for one title, choose **Details → Custom type and controls**, pick a preset and save the book. The idle screen remains global.

| Persona | Reading experience |
|---|---|
| Ants | Tiny 14 px Lora, paper, tight rows, compact paragraphs and narrow margins in full screen |
| Hawk | Large 24 px Atkinson, paper, extra space between letters and lines, automatic rotation |
| Owl | Amber Lora in full screen, loose lines, no progress bar, tide clock |
| Paperback | Sepia Lora, wide margins, airy paragraphs and chapter progress. Hold for contents |
| Terminal | Green Plex Mono, compact lines, automatic rotation. Double tap for full screen |
| Skimmer | Lexend with bold word starts. Swipe by chapter and tap by page |
| Voyager | Night Atkinson, full screen and automatic rotation. Taps only for page turns |
| Southpaw | Midnight Lexend. Left tap advances, double tap opens contents |

Each choice copies the 16 setting values, so accounts, reading history and book positions remain unchanged. All eight work without optional font packs. The display menus stay portrait.

See [roadmap](spec/roadmap.md) for the family library and morning edition.

## On the device

- Tap a title to read. Tap the left or right side to go back or forward. Swipe horizontally for page turns by default.
- Tap **Home** at the top left to return to the shelf, or swipe down on the reading page, including in full screen. Tap Chapters when available. The center of the bottom row jumps through ten positions. The other two corners change size and paper color.
- **Settings** on the shelf or **Setup** in a book opens the global menu. Tap values to cycle through them. Use Prev and Next to move through settings. Tap Done to exit or Home to see your books. A long press opens settings by default.
- Tap **Buttons** between Prev and Next to toggle Standard and Large. Large gives the shelf, chapter list and settings three taller rows per page instead of four. The reading bars grow from 36 to 54 pixels. You can also choose **Reader buttons** in Honya settings or use the button size action in Shoji Presets. This global preference survives a restart and stays independent of the book, font and persona.
- The reading page rotates in Auto mode. Menus stay portrait. Tap the middle of a full-screen page to reveal navigation. Tap the center again to hide the bars. Position is stored as a UTF-8 offset so changing layout keeps your place.
- Tap **Connect** for a three-minute, single-use code. The pairing screen shows the IP address or offline state. Tap **Cancel** to dismiss it.

## Tide clock

![Tide clock with a tilted water surface](docs/tide.png)

With 31 or more real covers and a synchronized clock, automatic idle mode alternates by Eastern calendar day. Cover days advance through the shelf every 20 seconds. The manual clock button always shows water.

Tap **Clock** at the top of the shelf, use **Show clock** on the web or in Shoji's reader, or wait 90 seconds on the shelf or four minutes while reading. Tap anywhere to wake without turning the page. The QMI8658 accelerometer drives the water. A damped wave model responds to changes in tilt and keeps a gentle swell when the device rests. The gyroscope and microphone are not required.

The display uses 24-hour US Eastern time with the current US daylight saving rule. Wi-Fi time sync is automatic. After losing power away from Wi-Fi it will show dashes until synchronized. With a PC data cable, `make sync` sets the clock from the PC and `make clock` also shows the clock. The USB fallback only advances the display clock, never the timestamps used to expire login credentials.

## Remember a browser

After upgrading, pair once at **https://neonleaf.local/**. Leave **Remember this device** checked. Give each browser an optional name such as Matt Laptop or Phone. The browser keeps a private cookie for up to one year, including across reader restarts. Use the same browser profile and hostname. Clearing cookies, closing a private browsing window or switching profiles can require a fresh code. On a borrowed computer, uncheck the box. Temporary access lasts up to a day or until the board restarts. Shoji still uses temporary sessions.

The reader keeps up to six browser registrations. The shelf's **Connect → Devices** menu lists the saved names. Tap a name and confirm **Forget** to revoke it, or choose **Forget all** and confirm to revoke every saved and temporary session. In a browser, **Sign out & forget** removes that registration. The original workstation can use `make revoke` over HTTPS to clear all sessions and any pending code. Books, reading positions and workstation ownership are unaffected.

Miniframework's session module generates and checks the credentials. The board stores the digest, device label, slot and creation time in the neonleaf NVS namespace. The simulator uses a separate local key-value directory. These records are independent of both rotating bookshelf snapshots, so restoring a previous reading position cannot restore a revoked cookie. A session issued before clock synchronization is dated on first use with a synchronized clock. Only use remembered access on a trusted browser. Anyone using its profile can control the reader and remove books.

## Load books

Open [neonleaf.local](https://neonleaf.local/) with the household CA trusted. Pair with the screen code. Select a UTF-8 text file or a DRM-free EPUB, check the title and choose **Send to reader**. The browser follows EPUB spine order, extracting text on your computer or phone. It requires a modern browser with DecompressionStream. The Windows simulator uses [loopback](http://127.0.0.1:3188/). In Git Bash, use `make run` and then `make pair-local` from a second shell.

If the network is weak, send plain text over the USB-C cable. In Git Bash from this directory, run

```bash
make usb
make send BOOK="C:/Books/Example.txt"
```

The loader checks the USB identity before writing. Use `SERIAL=COM16` or the current port. The USB interface supports importing text, reading hardware counters, setting the fallback clock and opening the clock display. Anyone with physical access can add books. An identical book returns the existing ID.

The browser, Shoji and touchscreen change the same active book. Use **Sync** in the browser after a physical page turn. Use `make shoji` from the original PC or open https://neonleaf.local in Fusuma’s Board-served Shoji. The reader supplies the forms. Shoji supports the shelf, opening, reading, paging, jumping and display settings. Browser import and removal are separate. Close a book before removing it. Built-in titles are permanent.

## Scope

- 1,500,000 UTF-8 bytes per volume and 50 shelf entries including the two built-ins. The active book is paginated in RAM. Internal storage allows 7,000,000 imported text bytes when a card is absent. Browser limits are 40 MB compressed input and 12 MB of extracted EPUB text sections. Ordinary stored or deflated UTF-8 EPUB sections are supported. No DRM, Kindle account sync, PDF, inline images or original typesetting.
- The included typefaces are [Lora](fonts/OFL.txt), [Atkinson Hyperlegible](fonts/atkinsonhyperlegible-OFL.txt), [IBM Plex Mono](fonts/ibmplexmono-OFL.txt), [Lexend](fonts/lexend-OFL.txt), [Andika](fonts/andika-OFL.txt) and [Alegreya](fonts/alegreya-OFL.txt). Their SIL Open Font Licenses are included. The board uses a four-bit antialiased atlas of common Latin characters and punctuation. Unsupported characters display as question marks. Regenerate with `python -X utf8 scripts/font.py` with Pillow installed.
- The internal FAT volume keeps the index, preferences and reading log. New imports prefer /sd/NEONLEAF on the FAT or exFAT card. Existing internal books stay in flash. Never remove a card while powered. The reader never formats a card. The SD driver shares SPI2 with the LCD using GPIO40 for MISO and GPIO41 for chip select. Each book gets a generated filename, independent of title. The last two shelf snapshots use sequence numbers and SHA-256 checksums. Incomplete transfers are outside the shelf. The importer accepts a single upload at a time. Flash is unencrypted and the previous tracker files are retained outside the reader’s library. Treat the board and backups as private.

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

See [Waveshare’s schematics and examples](https://docs.waveshare.com/ESP32-S3-Touch-LCD-2/Resources-And-Documents) and [the board record](../../boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md).

## Commissioning on 20 December 2026

COM16, MAC `28:84:85:88:ce:28`. The app-only image was 1,747,360 bytes. The verified SHA-256 was `281262a35d4a89e8b80de1681948846e07312a9a48769111c6b6b696e73519de`. The touch controller reported 0xB6 and the frame counter advanced when a 1,902-byte story was uploaded in two chunks over USB. After reset all three titles remained on the shelf. The six host tests, browser regression and Shoji guest-screen test passed against the local service. The desk Wi-Fi scan saw the target at -91 dBm and the device had no IP at the last check. Physical taps and a live HTTPS connection still need confirmation.

## Remembered browsers and clock update

On December 20 the guarded COM16 update installed a 1,795,712-byte image with SHA-256 `c50d685a6792cacd3fefee7a5868ac0bd64f7dbbad7fd9d2c8570446e8f28539`. The 3 MiB active slot has 1,350,016 bytes of headroom. The second slot retains a previous app. The 7 MB import limit is a separate storage budget.

All ten Rust tests, Chromium restarts, revocation and the Shoji public screen passed on loopback. A hardware reset retained the three books. On USB, the clock advanced 54 frames and recorded 54 new accelerometer samples in approximately five seconds. Touch chip ID was 0xB6. The desk network remained out of reach so the persisted browser cookie test used the simulator.

## Waterline calibration

The portrait clock uses the QMI8658 Y axis for side-to-side tilt. With the top edge level, measured readings were about +7,900 on X and +30 to +402 on Y. Lowering the right edge gave −4,685 on Y. The water climbs the lowered side. A 580-count dead band covers the upright and tabletop offsets, with pitch compensation and damped motion beyond it.

The December 20 app-only update verified as `e696e0e98fa51adfb3c9c0e27032181ba2874463ba91bbb6444d89f7ed3134ae`. All 11 Rust tests, including the measured positions and a mirrored tilt, plus browser and Shoji checks passed. The device retained its three books and reading position after reboot.

## Honya hardware verification on December 21, 2026

The guarded COM16 app-only upload verified SHA-256 `d7ee3c22cc60a7a4fab60070af3a45c0c6a6d06a25ea16ad1c93f832fcb027f3` at offset 0x10000, 2,194,096 bytes. The card reported 62,534,975,488 bytes of raw capacity. With no Wi-Fi IP, the Windows helper downloaded The Yellow Wallpaper and Pride and Prejudice, sent them over USB, and backed up the shelf. A remove and restore test of The Yellow Wallpaper recovered its normalized text digest and cover. Pride and Prejudice took about 35 seconds from download to shelf and produced 62 contents entries. A later reboot retained the five shelf entries and both optional font packs. Standard Ebooks was checked through EPUB extraction and cover conversion. The article extractor and catalog details were tested against live sites.

The 15 Rust tests and Chromium simulator checks cover the menus, layouts, gestures, storage, pairing and reporting. Physical swipes, visual orientation and an overnight cover change still need hands-on observation. The automatic cover threshold was exercised with synthetic covers. Direct board HTTPS could not be tested from the desk.

## Presets and wireless checks on December 21, 2026

The COM16 application image at 0x10000 verified as SHA-256 `ca6048b13195d0476a25606a58d5ca7406e19aab820ede6ce66598273d94a65e`. The new firmware kept the five shelf entries and 62,534,975,488-byte card. The main task now serves requests and the TLS worker uses PSRAM. This avoids a startup allocation failure that left USB and the display working while the server was offline.

The physical reader ran two hotspot start/stop cycles over authenticated USB. Windows saw Neonleaf-CE28 at 86% with WPA2/CCMP. The firmware checks the live AP interface at 192.168.4.1 before reporting success. The PC stayed on household Wi-Fi, so this checks the beacon and radio changes only. In Honya, a failed Wi-Fi request at the desk recovered by selecting USB. Chromium displayed all eight presets on the connected reader with no overflow at 375 px. Seventeen Rust tests and the simulator browser checks passed.

Honya reuses a pinned TLS connection for consecutive import, export and font chunks. It discards the connection on a target change or after five seconds idle at the next request. A loopback TLS test sent thirteen requests over two target addresses with two handshakes. This does not measure over-the-air speed.
