# hello_wifi_py

A web page served by an ESP32-S2 Mini, written in MicroPython. You preview changes on your PC, and copy them to the board
in about three seconds.

## Install

On a PC, with Python 3:

```sh
cd demos/hello_wifi_py
python dev_server.py        # http://localhost:8000
```

For a [board](../../boards/BOARD_SKILL_ESP32_S2_MINI.md), copy `config_example.py` to `config.py` and add your Wi-Fi. Then,
in PowerShell:

```powershell
.\flash_micropython.ps1 -Port COMn     # once; replaces what is on the board
.\deploy.ps1 -Port COMn                # after every change
```

Open http://esp32.local. The [MicroPython guide](../../docs/micropython/index.md) covers ports, first-time setup and Wi-Fi
signal.

## Use

Edit `app.py` and refresh the browser. A route is a function that returns a status, a type and a body, and the same file
runs in both places.

To change a running board from a live Python prompt:

```powershell
python -m mpremote connect COMn repl    # Ctrl+] leaves
```

## Prior art

- **[Microdot](https://github.com/miguelgrinberg/microdot)** is a proper web framework for MicroPython. Use it when you
  need more than a few pages. This has no dependencies, so you can read all of it.
- **[`hello_wifi`](../hello_wifi/)** is the same page in C.

## Limits

- One request at a time, and about 1 MB of memory for your code.
- No HTTPS.
- Far slower than C, which rarely shows on a page like this. See [the trade-offs](../../docs/micropython/trade_offs.md).
