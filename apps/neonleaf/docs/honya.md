# Honya, the Windows library for Neonleaf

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

See [roadmap](../spec/roadmap.md) for the family library and morning edition.
