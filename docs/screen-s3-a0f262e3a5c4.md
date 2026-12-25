# Pocket display on COM17

On December 20, 2026, a second screen appeared on USB Serial/JTAG, 303A:1001, MAC `a0:f2:62:e3:a5:c4`. The identity differs from Neonleaf and both recorded 1.47-inch units. The owner describes an exposed thumb-drive shape with a tiny display, onboard parameters and wireless scans.

Esptool reported ESP32-S3 v0.2, 8 MiB embedded PSRAM and 16 MiB quad flash. The original firmware contains an Arduino ESP-IDF 4.4.5 app with TFT_eSPI, LVGL and strings for onboard parameters, SD size and wireless scans.

The full 16,777,216-byte capture is `factory-backups/screen-s3-a0f262e3a5c4.bin`. The digest comparison against the entire device succeeded. SHA-256 is `254d196beee246bf1ff9daef068c67945aeb540495bcc97a7b2d8e169695414f`. This file is gitignored and should remain private. The ROM probes reset the board and did not write flash.

The [T-Dongle-S3 Plus](https://wiki.lilygo.cc/products/t-dongle-series/t-dongle-s3-plus/) matches the memory and form factor. Other N16R8 dongles exist. The exact board, LCD controller, resolution and pinout are unconfirmed. Verify markings before selecting a driver. No project has been assigned to this board.
