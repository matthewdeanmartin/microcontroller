# Waveshare ESP32-S3-Touch-LCD-1.47

For anyone with the **Touch** 1.47-inch board. **Measured** means read from one unit with esptool or the factory
boot log. The rest comes from Waveshare or the CircuitPython port, linked at the end.

## The short version

It has the same 172 × 320 screen size as the [C6 LCD 1.47](BOARD_SKILL_ESP32_C6_LCD_1_47.md), but it is a
different design with different drivers and pins:

- **A dual-core 240 MHz S3, 8 MB of PSRAM and 16 MB of flash.** Full-screen framebuffers (110 KB) and large
  responses fit.
- **A touchscreen**, so on-screen buttons can replace BOOT.
- **A battery charger** for a LiPo cell. No battery is included.
- **No RGB LED.** None is listed, and the factory demo shows none.

## Identity (measured)

```text
Chip:          ESP32-S3 (QFN56), revision v0.2, sold as ESP32-S3R8
Features:      Wi-Fi, BLE, Embedded PSRAM 8MB (AP_3v3)
CPU:           dual-core Xtensa LX7, 240 MHz
Crystal:       40 MHz
USB mode:      USB-Serial/JTAG (native USB, one Type-C port)
USB ID:        303A:1001
Flash:         16 MB, quad (QIO, 80 MHz); manufacturer 0x20, device 0x4018
PSRAM:         8 MB octal (OPI), AP Memory gen 3, 3 V
```

| | S3 Touch LCD 1.47 | C6 LCD 1.47 |
|---|---|---|
| CPU | 2 × 240 MHz Xtensa, FPU | 1 × 160 MHz RISC-V, no FPU |
| Flash | 16 MB | 4 or 8 MB |
| PSRAM | 8 MB | none |
| Screen | 1.47" 172 × 320, **JD9853**, capacitive touch (AXS5106L) | 1.47" 172 × 320, ST7789, no touch |
| Radio | Wi-Fi 4 (2.4 GHz) + BLE 5 | Wi-Fi 6 (2.4 GHz) + BLE 5 + 802.15.4 |
| SD slot | 4-bit SDMMC (fast) | SPI |
| Battery | LiPo charging (ETA6098) + voltage reading | no |
| RGB LED | no | yes |
| Buttons | BOOT, RESET | BOOT, RESET |

Both have the USB ID `303A:1001`. Tell them apart by MAC.

## Pin reference

| Function | GPIO | Source |
|---|---|---|
| LCD SPI clock / MOSI | 38 / 39 | CircuitPython |
| LCD CS / DC / reset | 21 / 45 / 40 | CircuitPython; DC and reset match the factory log |
| LCD backlight (PWM, active high) | 46 | CircuitPython |
| Touch I2C SCL / SDA | 41 / 42 | both |
| Touch interrupt / reset | **48 / 47** | **Measured.** The factory log has them swapped |
| SD CLK / CMD / D0–D3 | 16 / 15 / 17, 18, 13, 14 | both |
| BOOT button | 0 | factory log |
| UART TX / RX | 43 / 44 | CircuitPython |
| Octal PSRAM | 33–37 | never use these |

**Touch (measured):** the interrupt pulses once per report and does not stay low, so keep reading register 0x01
until the count is 0. A register read needs a write, a STOP, then a read. A repeated start returns zeros. The ID
is `510601`, firmware 256.

**Battery:** readable through an ADC, but the pages above don't name the pin. Check the schematic.

## Writing firmware for it

- Target `xtensa-esp32s3-espidf`. Turn on PSRAM in **octal** mode: `CONFIG_SPIRAM=y` and
  `CONFIG_SPIRAM_MODE_OCT=y`. Rust needs the `esp` toolchain (`espup`).
- An ST7789 driver won't work. The JD9853 needs its own start-up sequence, which Waveshare's demo and the
  CircuitPython port both have. It also needs a 34-pixel column offset, like the C6.
- The factory demo runs the backlight at 100%. Waveshare recommends 50% or less for the C6 board's panel, and
  40–50% is a sensible choice here too.

Memory from the factory boot (measured):

| Pool | Size |
|---|---|
| Internal RAM for the heap | 203 + 21 + 32 KiB (plus 7 KiB RTC) |
| PSRAM added to the heap | 8,192 KiB |
| Reserved internal for DMA | 32 KiB |

## Factory firmware (measured)

Waveshare's `factory` demo (ESP-IDF 5.3.2, built May 8, 2025) boots in about 1.2 s, of which 0.7 s is the PSRAM
test. It then calibrates the battery, starts the screen, touch and LVGL, and watches the BOOT button. Two
errors in its log are harmless:

- "connect to the AP fail": it was built with someone else's Wi-Fi network.
- An SD card timeout, when no card is in the slot.

The flash holds `nvs` (24 KB at 0x9000), `phy_init` (0xf000) and one **6 MB app** at 0x10000. The other
9.9 MB is free.

## Back up and recover

Copy the whole flash before you write anything, then restore it the same way if you need to. The copy takes
under four minutes:

```sh
python -m esptool --port COMn flash_id                                                       # identify
python -m esptool --chip esp32s3 --port COMn -b 921600 read_flash 0 0x1000000 factory.bin    # back up
python -m esptool --chip esp32s3 --port COMn -b 921600 write_flash 0 factory.bin             # restore
```

If the board stops showing up on USB, hold **BOOT**, tap **RESET** and release BOOT. The ROM bootloader always
answers.

## References

- [Waveshare product page](https://www.waveshare.com/ESP32-S3-Touch-LCD-1.47.htm): components, ETA6098 charger, 22-pin header, -M variant (header pre-soldered)
- [Waveshare docs](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.47): specs, JD9853 + AXS5106L; schematic under Resources
- [CircuitPython board port](https://github.com/adafruit/circuitpython/pull/10689): pin map and JD9853 init sequence
- [LovyanGFX request](https://github.com/lovyan03/LovyanGFX/issues/746): community pins

---

[My units of this model](my-boards.md#s3-touch-lcd-147-288485b170e4). [Merit Ledger](https://github.com/matthewdeanmartin/merit_ledger) runs on it.
