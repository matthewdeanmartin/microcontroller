# Waveshare ESP32-C6-LCD-1.47

For anyone with the **non-Touch** 1.47-inch board. **Measured** means read from one unit. Wiring and nominal
features come from Waveshare's pages, linked at the end.

**Check that the label doesn't say `Touch`.** The
[Touch model](https://docs.waveshare.com/ESP32-C6-Touch-LCD-1.47) has a different display chip, a touch
controller, a motion sensor, battery circuitry and different pins. Its drivers don't work here.

## What it is

| Property | Value |
|---|---|
| CPU | One RISC-V core at 160 MHz, no FPU, plus a low-power core (up to 20 MHz) |
| Flash | 4 MB (FH4 chip) in Waveshare's docs. **One unit measured 8 MB (FH8)**, so ask yours |
| RAM | 512 KiB + 16 KiB low-power. No PSRAM |
| Radio | 2.4 GHz Wi-Fi 6, BLE 5 and 802.15.4 |
| Screen | 172 × 320 TFT, ST7789 family. No touch |
| RGB LED | WS2812B on GPIO8. The clear layer behind the screen spreads its light |
| Buttons | BOOT and RESET |
| Storage socket | microSD, over SPI |
| USB | Native USB Serial/JTAG over Type-C, `303A:1001` |

It has no motion, humidity or light sensor. The chip can report its own temperature, which is not the room's.

```text
Chip:          ESP32-C6FH8 (QFN32), revision v0.2        (measured)
Features:      Wi-Fi 6, BT 5 (LE), IEEE802.15.4,
               Single Core + LP Core, 160MHz, Embedded Flash 8MB
Crystal:       40MHz
Flash ID:      manufacturer 20, device 4017
```

## Pin reference

| Function | GPIO |
|---|---|
| LCD / SD MOSI | 6 |
| LCD / SD SCLK | 7 |
| LCD CS | 14 |
| LCD DC | 15 |
| LCD reset | 21 |
| LCD backlight | 22 |
| WS2812 RGB data | 8 |
| BOOT | 9 |
| SD MISO | 5 |
| SD CS | 4 |
| USB D− / D+ | 12 / 13 |

The screen and the card share an SPI bus with separate chip selects. Don't reuse these pins.

## Driving the screen

- Panel coordinates need an X offset of 34. Waveshare's mirror, colour and register settings are in
  [`display.c`](../demos/screen_info/main/display.c).
- With ESP-IDF's `esp_lcd`, BGR order and inversion on, send RGB565 in the CPU's **native** byte order.
  Big-endian gave a pink background with green speckles.
- Without PSRAM, draw in strips. `screen_info` uses an 8,256-byte buffer, where a full frame takes 110,080.
- Without an FPU, use integers for per-pixel maths. Blending with floats took seconds per frame.
- Keep the backlight at **50% or lower**. Waveshare warns that high brightness can overheat and discolour the
  panel.

## The SD card slot

The card is optional. The board boots, joins Wi-Fi and drives the screen without one, so `0 MB SD card` in the
factory demo only means that no card is mounted. Waveshare's pages don't give a maximum size. No card has been
tested here yet.

## Flashing

esptool enters the bootloader by itself, so you don't need the buttons:

```sh
python -m serial.tools.list_ports -v
python -m esptool --chip esp32c6 --port COMn flash_id
```

The bootloader goes at **0x0**, the partition table at **0x8000** and the app at **0x10000**. The target is
**esp32c6**, not S2 or S3. An app image on its own is not a complete image for address zero.

Copy the whole flash before the first write, using the size that `flash_id` reports. This is for 8 MB:

```sh
python -m esptool --chip esp32c6 --port COMn read_flash 0 0x800000 factory.bin
python -m esptool --chip esp32c6 --port COMn write_flash 0 factory.bin    # puts it back
```

If the board doesn't appear at all, try the cable first.

## What to expect from it (measured)

With the [`screen_info`](../demos/screen_info/README.md) dashboard running:

| Resource | Measurement |
|---|---|
| Total heap | 369,500 bytes |
| Free heap | 268,588 bytes; varies with traffic |
| Largest free block | 245,760 bytes |

There is plenty of flash for a small dashboard, but far less working memory than on an S3 with PSRAM.

Joining Wi-Fi sometimes took 5 to 10 tries of several seconds each. Retry forever, allow up to a minute per try,
wait a few seconds between tries, and keep the screen usable meanwhile.

## References

- [Board overview, pinout, SD socket and RGB layer](https://docs.waveshare.com/ESP32-C6-LCD-1.47)
- [Schematics and example firmware](https://docs.waveshare.com/ESP32-C6-LCD-1.47/Resources-And-Documents)

---

[My units of this model](my-boards.md#c6-lcd-147-acebe61e1340). In this repo, [Game Matcher](../apps/gamematcher/README.md) and
[`screen_info`](../demos/screen_info/README.md) run on it.
