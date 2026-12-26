# Install Home Mail on a board

The board is an ESP32-S3 N16R8, MAC `a4:cb:8f:d3:4e:a4`, at `homemail.local`. **It holds the household's real
mail, and there is no second copy.** [The board guide](../../miniframework/docs/BOARDS.md) explains the commands.

## ESP32-S3 N16R8

Run `make firmware`. Wi-Fi comes from `HOMEMAIL_SSID` and `HOMEMAIL_WIFI_PASSWORD`, or else from the household's `mastomini_rs/.env`. [The board guide](../../miniframework/docs/BOARDS.md) covers `make update`, `make undo` and `make probe`. This builds a 16 MiB quad-flash, octal-PSRAM image with a 4 MiB application partition. The firmware embeds its Wi-Fi credentials and TLS key. Keep build artifacts private.

For a fresh board, start with an empty directory for the mail volume. After flashing, open the HTTPS setup form to create the owner. To preload additional addresses, use the CLI in the data directory before generating the volume. Use ESP-IDF's `components/fatfs/wl_fatfsgen.py` with that directory, `--partition_size 0xBF0000 --sector_size 4096 --long_name_support --output_file storage.bin`. Run Python with `-X utf8` on Windows. First installation uses the generated bootloader at 0, partition table at 0x8000, application at 0x10000 and provisioned volume at 0x410000. Verify the chip, MAC, flash capacity and partition layout before writing. Subsequent application updates with this layout write only the application. A failed mount leaves the volume intact and SMTP reports a temporary failure.
