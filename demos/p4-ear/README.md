# P4 Ear

Tests the microphone on a [Waveshare ESP32-P4-WIFI6](../../boards/BOARD_SKILL_ESP32_P4_WIFI6.md). It records four seconds
through the programming cable and plays them on your PC.

It runs in the board's memory only, so whatever is installed on the board stays there.

## Install

You need Windows, Git Bash, ESP-IDF 5.5.3 in `C:\Espressif`, and Python 3.12 with:

```sh
python -m pip install esptool pyserial numpy
```

It accepts only one board, for safety. Put your adapter's serial number and your board's MAC at the top of `listen.py`.

## Use

```sh
make -C demos/p4-ear listen
```

Wait for the countdown, then speak or clap. `make -C demos/p4-ear probe` checks for the audio chip without using the
microphone.

If you write your own firmware for this board, three things here took time to find:

- Set GPIO11 to input with pull-up **after** configuring I2S. Otherwise you may record silence.
- The microphone is the left channel.
- Keep cache support on in a RAM-only build, or the P4 can't allocate memory for audio.

## Prior art

- [ESP-IDF's ES8311 example](https://github.com/espressif/esp-idf/tree/master/examples/peripherals/i2s/i2s_codec/i2s_es8311)
  uses the same audio chip and can echo the microphone to a speaker.
- [Kikimimi](../../apps/kikimimi/) goes on from here to voice commands.

## Limits

- The test restarts the board.
- Recordings aren't saved.
- Ignore the flash command that ESP-IDF prints after a build. This image isn't meant for flash.
