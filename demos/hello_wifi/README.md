# hello_wifi

The smallest useful ESP32 program: it joins your Wi-Fi and serves a web page. Written in C with ESP-IDF, for the
[ESP32-S2 Mini](../../boards/BOARD_SKILL_ESP32_S2_MINI.md).

## Install

You need Windows, ESP-IDF 5.5.3 and PowerShell (ESP-IDF doesn't work in Git Bash). The
[setup guide](../../docs/basic_setup/index.md) starts from an unopened board.

```powershell
. .\idf-env.ps1                # at the repo root; the first dot matters
cd demos\hello_wifi
idf.py menuconfig              # Hello WiFi: your network and password
idf.py build
idf.py -p COMn flash monitor   # Ctrl+] leaves the monitor
```

For the first flash, hold **BOOT**, tap **RST** and release **BOOT**, so that a port appears. Tap **RST** again afterwards.

## Use

The monitor prints `got IP:` and an address. Open it to see uptime and free memory. `/health` answers `ok`.

The program is in `main/hello_wifi.c`, and [the guide](../../docs/basic_setup/the_project.md) walks through it.

## Prior art

- [ESP-IDF's own Wi-Fi station example](https://github.com/espressif/esp-idf/tree/master/examples/wifi/getting_started/station)
  joins a network without serving a page.
- [`hello_wifi_py`](../hello_wifi_py/) does the same in Python, and is quicker to change.

## Limits

- 2.4 GHz Wi-Fi only.
- No HTTPS, and no `.local` name.
- If it connects but no page loads, your router may be isolating devices from each other.
