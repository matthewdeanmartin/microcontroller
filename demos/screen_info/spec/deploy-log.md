# Screen Info bring-up

## Bring-up, September 30, 2026

Built with the installed ESP-IDF 5.5.3 and flashed COM17; esptool verified the
written image hashes. All seven POST stages completed. The board obtained
`192.168.1.163`, and both `/` and `/api/status` returned successfully. Live
telemetry reported 8,388,608 flash bytes, a mounted SPIFFS filesystem with
5,715,521 usable bytes, and an absent/unavailable SD card. The user confirmed
that the physical LCD displays live readings and BOOT switches views. Physical
LED patterns have not yet been independently confirmed by the user.
Credentials, factory backup, build output and console logs remain
ignored. `serial.log`, `flash.log` and `build.log` contain the local bring-up
records; the original full-flash backup is `factory-backup.bin`.

The updated firmware joined in one attempt (three seconds). Both web view
controls were exercised: status changed to `memory`, then back to `live`.
The device remained connected and reported its 60-second attempt budget.
Forced failure/slow DHCP recovery remains untested.
