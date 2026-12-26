# Neonleaf

A pocket e-reader on the [Waveshare ESP32-S3-Touch-LCD-2](../../boards/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md), a board with
a two-inch colour touch screen. You tap or swipe to turn pages, and it works without Wi-Fi.

Honya, its companion on a Windows PC, finds free books, sends them to the reader and keeps backups.

![Bookshelf](docs/shelf.png) ![Night reading](docs/night.png) ![Large print on paper](docs/paper.png)

## Install

On a PC, with Rust, `make`, Bash and Python 3. This runs the reader in a simulator:

```sh
cd apps/neonleaf
make run            # http://127.0.0.1:3188
make pair-local     # in a second shell: prints the code to sign in
```

For a board, follow [Install an app](../../miniframework/docs/INSTALL.md), then run `make firmware`. **`make deploy` is
tied to the author's unit**: it expects that board's MAC, and a partition table that is already in place. For your own,
change the MAC in `boards.py` and `scripts/usb.py`, and write the bootloader, partition table and app yourself the first
time.

## Use

**Read:** tap a title, then tap the left or right side of the page. Swipe down for the shelf. Hold for settings. Eight
presets change the type, colours and gestures at once: Owl is amber on black, and Hawk is large print.

**Add books**, any of these ways:

- **Honya**, over USB: `make honya`. Search Project Gutenberg and Standard Ebooks, or import EPUB, Markdown and text.
- **A browser**, over Wi-Fi: open https://neonleaf.local, enter the code on the reader's screen and choose a file.
- **The reader's own hotspot**, away from home: tap **Connect → Start hotspot**.

Left alone, it becomes a clock with water that moves when you tilt it.

[Using the reader](docs/reader.md) · [Honya](docs/honya.md) · [API](docs/api.md)

## Prior art

- **[CrossPoint](https://github.com/crosspoint-reader/crosspoint-reader)** is open firmware for a small e-paper reader,
  and **[atomic14's EPUB reader](https://github.com/atomic14/diy-esp32-epub-reader)** runs on ESP32 e-paper boards. E-paper
  is easier on the eyes and the battery. Neonleaf's LCD has colour, animation and its own light.
- **[Calibre](https://calibre-ebook.com/)** manages a real library. Honya only looks after this reader's shelf.

## Limits

- No DRM, PDF or pictures inside books. Text is limited to common Latin characters.
- 50 books, up to 1.5 MB of text each. Honya splits longer ones.
- An SD card is optional. Turn the reader off before you remove it.
- Books and reading history aren't encrypted, on the reader or in backups.
