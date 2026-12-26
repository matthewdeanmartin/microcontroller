# Kikimimi

Ears for [Tsuku](../tsukumogami/), the agent on an ESP32-P4 board. Say "Hi ESP" and one of nine short commands, and a panel
on your Windows PC answers.

The board recognises the words itself. No recording or transcript is saved or sent anywhere.

## Install

You need a board that runs [Tsuku](../tsukumogami/README.md#install), joined to a Windows PC by its programming cable.
Kikimimi's firmware is part of Tsuku's, so there is nothing else to flash. The panel needs Git Bash, Python 3.12 and:

```sh
python -m pip install pyserial pywin32
make -C apps/kikimimi ears
```

The panel looks for the author's USB adapter. Put your adapter's serial number in `board.py`.

## Use

1. Tell everyone in the room, then click **Listen**. The microphone always starts muted.
2. Say **Hi ESP**, letter by letter. Wait for **Say a command**.
3. Say one of these within six seconds:

| Phrase | What happens |
|---|---|
| What time is it | Shows the time |
| Show the clock | Shows the clock on a connected [Neonleaf](../neonleaf/) |
| Set a one minute timer, Set a five minute timer | Starts a countdown, replacing any other |
| Cancel the timer | Stops it |
| Check the house | Asks Tsuku if it is healthy |
| Send a notification | Sends a fixed check-in message |
| Test the alarm | Shows a test notice |
| Stop listening | Mutes the microphone |

Click **Mute** or close the panel to stop. With [Kotodama](../kotodama/) installed, replies are spoken too. You can also
have notifications emailed to yourself. [Details](docs/details.md)

## Prior art

- **[ESP-SR](https://github.com/espressif/esp-sr)**, from Espressif, does the listening here: its WakeNet and MultiNet
  models.
- **[Home Assistant's Assist](https://www.home-assistant.io/voice_control/)** understands free speech and controls a home.
- **[openWakeWord](https://github.com/dscripka/openWakeWord)** lets you train your own wake word, on a PC or Raspberry Pi.

## Limits

- **It is not a smoke alarm.** An experimental detector listens for alarm beeps. It can miss real ones and react to a TV.
  Keep working smoke alarms, and never wait for this to warn you.
- It works only while the panel is open and the cable is connected.
- The commands are fixed. Nobody can dictate text or start an AI task by voice.
- Anyone within earshot can use it.
