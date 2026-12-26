# hello_wifi_s3_py

A live dashboard of an ESP32-S3 board, served by the board itself in MicroPython: memory, temperature, Wi-Fi signal and
flash. The on-board RGB light shows how it is doing.

## Install

On a PC, with Python 3:

```sh
cd demos/hello_wifi_s3_py
python dev_server.py        # http://localhost:8123
```

For an [S3 N16R8](../../boards/BOARD_SKILL_ESP32_S3_N16R8.md), copy `config_example.py` to `config.py` and add your Wi-Fi.
Then, in PowerShell, using the port called **CH343**:

```powershell
.\flash_micropython.ps1 -Port COMn     # once
.\deploy.ps1 -Port COMn                # after every change
```

Use the `SPIRAM_OCT` build of MicroPython. The plain one works but hides 8 MB of memory.

## Use

Open http://esp32s3.local. `/api/stats` has the same figures as JSON.

| Light | Meaning |
|---|---|
| White | Starting |
| Amber, pulsing | Joining Wi-Fi |
| Green, breathing | Working |
| Blue flash | Answered a request |
| Red | Wi-Fi failed |

The board only sends numbers. Your browser keeps the history and draws the charts, because the board answers one request
at a time. [The guide](../../docs/esp32s3/index.md) explains the design.

## Prior art

- **[ESPHome](https://esphome.io/)** reports the same figures to Home Assistant with no code.
- **[housemetrics](../../miniframework/apps/housemetrics/)**, also in this repo, keeps history from many boards.

## Limits

- History lasts as long as the browser tab.
- No HTTPS and no sign-in.
- On a weak signal the `.local` name fails before the board does. Use its IP address.
