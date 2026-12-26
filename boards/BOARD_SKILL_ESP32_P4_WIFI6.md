# Waveshare ESP32-P4-WIFI6

For anyone with this board. It is also sold under the Meshnology name. **Measured** means read from one or more
units. This page is newer and thinner than the others, and gaps are marked.

## What it is

| Property | Value |
|---|---|
| CPU | Dual-core RISC-V plus a low-power core. **Chip revisions vary: v1.3 and v3.2 were both measured.** v3.2 runs at 400 MHz, v1.3 at 360 MHz |
| Flash | 32 MB (measured) |
| PSRAM | 32 MB (measured at boot) |
| Wi-Fi | None on the P4 itself. An ESP32-C6 on the board provides it over SDIO |
| Audio | ES8311 codec, a microphone, and an amplifier for a speaker |
| Storage socket | microSD |
| USB | CH343 bridge, `1A86:55D3`, so the port survives resets |
| Status light | Not recorded |

The P4 and its C6 have different MACs. esptool shows the P4's, and your router shows the C6's.

## Pin reference

| Function | GPIO |
|---|---|
| Wi-Fi SDIO (slot 1) clock / command / D0–D3 | 18 / 19 / 14–17 |
| C6 enable | 54 |
| Codec I2C SDA / SCL | 7 / 8 |
| Audio MCLK / BCLK / WS | 13 / 12 / 10 |
| Microphone in / speaker out | 11 / 9 |
| Speaker amplifier | 53, low to disable |

- The microphone is the left channel. Set GPIO11 to input with pull-up **after** configuring I2S. Otherwise one
  unit returned only zeros.
- The microSD card uses SDMMC slot 0, 4-bit: clock 43, command 44, D0–D3 on 39–42. LDO channel 4 powers it.

## Building and flashing

- The target is `esp32p4`, and the bootloader goes at **0x2000**.
- **Match the chip revision.** `flash-id` prints it. Firmware for revisions below 3.0 and firmware for 3.x are
  not interchangeable. In ESP-IDF 5.5.3, set `CONFIG_ESP32P4_SELECTS_REV_LESS_V3` to `y` for v1.3 and `n` for
  v3.2. Both use DIO flash mode and the 32 MB setting.
- **Keep the app in the first 16 MB of flash.** An app at 0x1010000 passed verification but didn't boot. Mapping
  code beyond 16 MB needs experimental support. Data can live above that.
- Send the console to the UART, so that boot logs reach the CH343 port.

```sh
python -m esptool --chip esp32p4 --port COMn flash-id
python -m esptool --chip esp32p4 --port COMn read-flash 0 0x2000000 factory.bin    # back up first
```

The factory firmware is ESP-Brookesia, built June 4, 2026. It uses the lower half of the flash.

## References

- [Waveshare docs](https://docs.waveshare.com/ESP32-P4-WIFI6) and [product page](https://www.waveshare.com/esp32-p4-wifi6.htm)
- [Schematic](https://files.waveshare.com/wiki/ESP32-P4-WIFI6/ESP32-P4-WIFI6-datasheet.pdf)
- [thumbOS's notes](../thumbos/docs/p4.md) on running a file server on it, and
  [`p4-ear`](../demos/p4-ear/README.md) for a microphone test

---

[My units of this model](my-boards.md#p4-wifi6).
