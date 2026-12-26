# Chonkster | first contact

This section records the original identification pass. For the later firmware deployment, see [P4 operations](../docs/p4.md).

On December 19, 2026 Windows reported a newly installed USB-Enhanced-SERIAL CH343 bridge on COM4, VID 1A86 and PID 55D3. The bridge also appears on S3 boards. Its COM number can change. Verify the device again before any future operation.

With permission to identify the attached hardware, a ROM probe ran in PowerShell from the repository root.

```powershell
python -X utf8 -m esptool --port COM4 --no-stub flash-id
```

| Field | Observation |
|---|---|
| Tool | esptool 5.4.0 |
| Chip | ESP32-P4 revision v3.2 |
| CPU | Dual core plus LP core, 400 MHz |
| Crystal | 40 MHz |
| Flash | 32 MB reported, manufacturer c8, device 4019 |
| Boot log | ESP-ROM esp32p4-eco7-20260109, SPI fast flash boot, DIO |

The tool reset the board after the probe. Additional reset-and-listen checks at 115200 baud produced the boot banner and loader messages. No erase, flash write, eFuse operation or firmware deployment took place. There is no factory backup from this probe. The exact PCB, PSRAM, companion radio, card socket, card presence and pinout remain unverified. A 32 MB flash reading says nothing about PSRAM capacity. Match the vendor listing and silkscreen before using an existing board profile.

## Relevant prior work

* [P4 configuration in miniframework](../../miniframework/crates/miniframework/src/esp/mod.rs) provides a dual-core configuration with remote Wi-Fi. The ESP-IDF project must supply the right pins and components.
* The neighboring mastomini checkout has `mastomini_rs/boards/p4/sdkconfig.defaults` for a Meshnology/Waveshare ESP32-P4-WIFI6 with 32 MiB PSRAM and 32 MiB flash. Its `mastomini_rs/components/p4-network/sd_card.c` mounts a TF card on slot 0 with power via LDO 4 while the C6 uses slot 1. It disables auto-format. Treat those as clues about a different board.
* The P4 needs a companion for Wi-Fi. [Espressif's P4 reference design](https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32p4/esp32-p4-function-ev-board/user_guide.html) illustrates a C6-based arrangement.
* [S3 N16R8](../../boards/BOARD_SKILL_ESP32_S3_N16R8.md) is a plausible 8 MiB PSRAM standard desktop target. [S2 Mini](../../boards/BOARD_SKILL_ESP32_S2_MINI.md) could target lighter applications. [C6 LCD](../../boards/BOARD_SKILL_ESP32_C6_LCD_1_47.md) has an interesting onboard card socket. Smaller devices could serve a calculator, calendar or configuration tool. These are proposed targets with no Shoji firmware yet.

## Before moving to hardware

Confirm board and ESP-IDF revision compatibility, preserve existing firmware and partition layout before changing anything, verify PSRAM and SD wiring, check companion firmware and test read-only card detection. Then benchmark SD alone, Wi-Fi alone and both concurrently. A simulator process per connection, an unbounded directory sort and 48 KiB base64 chunks are desktop choices. Revisit all three for an embedded build.
