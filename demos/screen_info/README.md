# Screen Info

Turns a [Waveshare ESP32-C6-LCD-1.47](../../boards/BOARD_SKILL_ESP32_C6_LCD_1_47.md) into a tiny status display. The
built-in screen shows Wi-Fi signal, IP address, temperature and memory, and a web page shows the same.

It is written in C with ESP-IDF, and is a compact example of driving that board's screen, light, SD slot and Wi-Fi
together.

## Install

You need Windows, PowerShell and ESP-IDF 5.5.3 in `C:\Espressif`. Copy the board's flash first, as its page explains.

```powershell
cd demos\screen_info
$env:SCREEN_INFO_WIFI_SSID = 'your-network'
$env:SCREEN_INFO_WIFI_PASSWORD = 'your-password'
.\build.ps1
.\deploy.ps1 -Port COMn
```

It needs a board with 8 MB of flash, and it isn't for the Touch model.

## Use

- Press **BOOT** to switch between the live view and memory and storage.
- Open the address on the screen for the web page. Its button changes the screen too. `/api/status` has everything as JSON.
- **The light:** amber means joining Wi-Fi, a green pulse means connected, and red flashes count the step that failed.

[Details, wiring and light codes](docs/details.md)

## Prior art

- **[Waveshare's demos](https://docs.waveshare.com/ESP32-C6-LCD-1.47/Resources-And-Documents)** are where the screen's
  settings come from.
- **[ESPHome](https://esphome.io/)** drives many small displays from a configuration file.

## Limits

- No HTTPS, sign-in or `.local` name.
- Insert an SD card before power-on. It has not been tried with a real card.
- The temperature is the chip's, not the room's.
