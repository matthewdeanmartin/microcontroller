# Waveshare ESP32-S3-Touch-LCD-2

For anyone with this board. **Measured** means read from one unit with esptool, its boot log or its flash.
The rest comes from Waveshare's pages, linked at the end.

## The short version

A dual-core 240 MHz ESP32-S3 with 8 MB of PSRAM, 16 MB of flash and more sensors than its smaller sibling:

- **2" IPS screen, 240 × 320.** 40% more pixels than the 1.47" boards, and a squarer shape. A small web-style
  layout (a header, a list, two buttons) fits comfortably.
- **Touch** (CST816D, single point).
- **Motion sensor** (QMI8658: accelerometer and gyroscope), so it knows which way up it is.
- **Battery socket** (MX1.25, 3.7 V LiPo) with charging on board. No battery is included.
- **Camera socket** for an OV2640 or OV5640. The `-C` variant ships with the OV5640.
- **microSD slot.**
- No RGB LED, speaker, microphone or real-time clock.

## Identity (measured)

```text
Chip:          ESP32-S3 (QFN56), revision v0.2, sold as ESP32-S3R8
Features:      Wi-Fi, BLE, Embedded PSRAM 8MB (AP_3v3)
Flash:         16 MB, quad; device 0x4018
USB mode:      USB-Serial/JTAG (native USB, one Type-C port)
USB ID:        303A:1001
```

Other native-USB ESP32-S3 and C6 boards have the same USB ID. Tell them apart by MAC, which
`esptool flash_id` prints. **Probing with esptool resets the board.**

## Compared with its siblings

| | **S3 Touch LCD 2** | [S3 Touch LCD 1.47](BOARD_SKILL_ESP32_S3_TOUCH_LCD_1_47.md) | [C6 LCD 1.47](BOARD_SKILL_ESP32_C6_LCD_1_47.md) |
|---|---|---|---|
| Screen | **2", 240 × 320, IPS, ST7789** | 1.47", 172 × 320, JD9853 | 1.47", 172 × 320, ST7789 |
| Touch | CST816D | AXS5106L | none |
| CPU | 2 × 240 MHz | 2 × 240 MHz | 1 × 160 MHz |
| RAM | ~320 KB + **8 MB PSRAM** | ~260 KB + 8 MB PSRAM | ~300 KB |
| Flash | 16 MB | 16 MB | 4 or 8 MB |
| Motion sensor | **QMI8658** | none | none |
| Battery | LiPo + charger | LiPo + charger | no |
| Camera socket | **yes** | no | no |
| RGB LED | no | no | yes |
| Wi-Fi | 4 (2.4 GHz) | 4 (2.4 GHz) | 6 (2.4 GHz) |

The display controller is the same family as the C6's, so an ST7789 driver for that board is a good starting
point. It needs the new size (240 wide, no 34-pixel offset) and the pins below.

## Pin reference

Both manufacturer schematics agree.

| Function | GPIO |
|---|---|
| LCD and SD MOSI / clock | 38 / 39 |
| LCD DC / CS | 42 / 45 |
| LCD backlight (active high) | 1 |
| SD CS / MISO | 41 / 40 |
| Touch SDA / SCL | 48 / 47 |

- The screen and the card share SPI2.
- Touch is at I2C address 0x15. ID register 0xA7 returned 0xB6 (measured). Portrait coordinates follow
  rotation zero in Waveshare's example.
- The display and touch resets share an optional link to GPIO0, which is also the boot strap. Leave it alone
  and reset the display in software.

## Factory firmware (measured)

A diagnostics screen written in Arduino (Arduino-ESP32 3.1.1 on ESP-IDF 5.3.2, built January 6, 2025). It shows
chip, memory, battery, temperature, Wi-Fi scan and motion readings, and looks for a camera. Over USB it prints
`Find CST816!`. Without a camera, two camera errors ending in `ESP_ERR_NOT_FOUND` are normal.

It uses Arduino's standard 16 MB layout:

| Partition | Offset | Size | Contents |
|---|---|---|---|
| nvs | 0x9000 | 20 KB | settings |
| otadata | 0xe000 | 8 KB | boots `app0` |
| app0 | 0x10000 | 3 MB | the diagnostics app |
| app1 | 0x310000 | 3 MB | empty (OTA slot) |
| ffat | 0x610000 | ~9.9 MB | empty, never formatted |
| coredump | 0xff0000 | 64 KB | crash dumps |

## Back up and recover

Copy the whole flash before you write anything. It takes about three and a half minutes:

```sh
python -m esptool --chip esp32s3 --port COMn -b 921600 read_flash 0 0x1000000 factory.bin
```

If the board disappears from USB after a bad flash, hold **BOOT**, tap **RESET** and release BOOT. The ROM
bootloader always answers.

## References

- [Waveshare product page](https://www.waveshare.com/ESP32-S3-Touch-LCD-2.htm): ST7789T3, CST816D, QMI8658, battery header and camera socket
- [Waveshare wiki](https://docs.waveshare.com/ESP32-S3-Touch-LCD-2): pinout image, schematic and demos under Resources

---

[My units of this model](my-boards.md#s3-touch-lcd-2-28848588ce28). In this repo, [Neonleaf](../apps/neonleaf/README.md) runs on it.
