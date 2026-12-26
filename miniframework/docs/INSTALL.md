# Install an app

This covers what every miniframework app shares. Each app's README has its own commands. You can try most of them
on a PC first, with no board.

## Try it on a PC

You need:

- [Rust](https://rustup.rs/), stable
- [Node.js](https://nodejs.org/) 24 or newer, for the Angular sites
- `make` and Bash. On Windows, use Git Bash
- [uv](https://docs.astral.sh/uv/), only for the Python tools

```sh
git clone https://github.com/matthewdeanmartin/microcontroller
cd microcontroller/miniframework/web && npm ci
cd ../../miniframework && make run-bundle     # housemetrics on http://127.0.0.1:8080
```

An app in one of the other repos (`partylocal`, `nanacoin`, `mastomini`, `merit_ledger`, `remotestorage`) expects
`microcontroller` to be cloned beside it.

## Make a certificate authority

You need this once, for HTTPS on boards. [mkcert](https://github.com/FiloSottile/mkcert) makes a suitable one:

```sh
mkcert -install
export MINIFRAMEWORK_CA_DIR="$(mkcert -CAROOT)"
```

Set that variable wherever you build. The scripts sign one certificate per app with this authority and never copy
its private key. Keep that key safe: whoever has it can impersonate any site to your devices.

Phones and other computers have to trust the authority too. A running board serves the public certificate at `/ca`
and explains how to install it at `/trust`.

## Put it on a board

1. **Buy the right board.** Each app's README names its model. [The board pages](../../boards) cover pins, flashing and
   recovery.
2. **Install the firmware tools:** ESP-IDF 5.5.3, the `esp` Rust toolchain from
   [espup](https://github.com/esp-rs/espup), and `ldproxy`. The scripts look for ESP-IDF in `C:\Espressif`, where
   Windows installers put it. Elsewhere, source ESP-IDF's and espup's export scripts first. Firmware builds are only
   tested on Windows.
3. **Copy the board's whole flash** before you replace what is on it. The board pages show how.
4. **Give it your Wi-Fi.** Put the settings in a file and name it: `export MINIFRAMEWORK_ENV=/path/to/wifi.env`.
   ESP32 boards need 2.4 GHz.

   ```sh
   MINIFRAMEWORK_WIFI_SSID=your-network
   MINIFRAMEWORK_WIFI_PASSWORD=your-password
   ```

5. **Name your board.** Put its MAC in the app's `boards.py`. Updates refuse any other board. `esptool flash_id`
   prints it.
6. Run `make firmware`, then the app's own first-install command. After that, use `make update PORT=COMn`.
   [Working on a board](BOARDS.md) explains the rest.

The firmware image contains your Wi-Fi password and the board's TLS key. Don't share it.

## If something fails

- [Troubleshooting](TROUBLESHOOTING.md) covers browsers that won't reach a board.
- A board that can't start blinks a step number and explains itself on port 8080.
- Boards are for a home network. Don't put one on the internet.
