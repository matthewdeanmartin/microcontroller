# Using the reader

## On the device

- Tap a title to read. Tap the left or right side to go back or forward. Swipe horizontally for page turns by default.
- Tap **Home** at the top left to return to the shelf, or swipe down on the reading page, including in full screen. Tap Chapters when available. The center of the bottom row jumps through ten positions. The other two corners change size and paper color.
- **Settings** on the shelf or **Setup** in a book opens the global menu. Tap values to cycle through them. Use Prev and Next to move through settings. Tap Done to exit or Home to see your books. A long press opens settings by default.
- Tap **Buttons** between Prev and Next to toggle Standard and Large. Large gives the shelf, chapter list and settings three taller rows per page instead of four. The reading bars grow from 36 to 54 pixels. You can also choose **Reader buttons** in Honya settings or use the button size action in Shoji Presets. This global preference survives a restart and stays independent of the book, font and persona.
- The reading page rotates in Auto mode. Menus stay portrait. Tap the middle of a full-screen page to reveal navigation. Tap the center again to hide the bars. Position is stored as a UTF-8 offset so changing layout keeps your place.
- Tap **Connect** for a three-minute, single-use code. The pairing screen shows the IP address or offline state. Tap **Cancel** to dismiss it.

## Tide clock

![Tide clock with a tilted water surface](tide.png)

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
- The included typefaces are [Lora](../fonts/OFL.txt), [Atkinson Hyperlegible](../fonts/atkinsonhyperlegible-OFL.txt), [IBM Plex Mono](../fonts/ibmplexmono-OFL.txt), [Lexend](../fonts/lexend-OFL.txt), [Andika](../fonts/andika-OFL.txt) and [Alegreya](../fonts/alegreya-OFL.txt). Their SIL Open Font Licenses are included. The board uses a four-bit antialiased atlas of common Latin characters and punctuation. Unsupported characters display as question marks. Regenerate with `python -X utf8 scripts/font.py` with Pillow installed.
- The internal FAT volume keeps the index, preferences and reading log. New imports prefer /sd/NEONLEAF on the FAT or exFAT card. Existing internal books stay in flash. Never remove a card while powered. The reader never formats a card. The SD driver shares SPI2 with the LCD using GPIO40 for MISO and GPIO41 for chip select. Each book gets a generated filename, independent of title. The last two shelf snapshots use sequence numbers and SHA-256 checksums. Incomplete transfers are outside the shelf. The importer accepts a single upload at a time. Flash is unencrypted and the previous tracker files are retained outside the reader’s library. Treat the board and backups as private.
