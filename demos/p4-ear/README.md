# P4 Ear

A one-shot test of the new Waveshare ESP32-P4-WIFI6 microphone over its programming cable. From the repository root in Git Bash on this Windows PC, run

```bash
make -C demos/p4-ear listen
```

Wait for the countdown, then speak or clap near the board. It takes four seconds of mono audio. The PC starts playing it about five seconds after the first sample, once the microphone is closed. This avoids a feedback loop. Turn up the Windows output yourself if needed. The program leaves Windows volume and mute settings alone.

- `make -C demos/p4-ear probe` checks for a device at the codec address without opening the microphone.
- `python -X utf8 demos/p4-ear/listen.py --chime` adds two short notes from the PC during capture to test the acoustic path. Build the image first if needed.
- `make -C demos/p4-ear build` compiles the RAM image with the local ESP-IDF 5.5.3 installation. The Makefile builds it on demand. The PC side uses Windows Python 3.12, esptool 5.4, pyserial and NumPy.

## Boundaries

The host finds CH343 serial `5CF7153460` and checks the P4 MAC `80:f1:b2:d7:33:91` before loading code. The test resets this board, runs in RAM, then resets back into its existing firmware. Use the commands above. Do **not** use the generic flash instructions printed by IDF. The full 32 MiB factory image matched the existing backup `thumbos/.local/backups/80f1b2d7260e-original.bin` on December 20, 2026.

The test has no network service and saves no audio file. It uses the P4 microphone only. A single command yields a maximum of 64,000 samples at 16 kHz, signed 16-bit little endian, over 921600 baud. The firmware discards the first 240 ms of startup noise. The player rejects incomplete or flat samples and requires the stop marker before playback. A high-pass filter reduces rumble and the replay gain is limited.

## Bring-up notes

The [Waveshare schematic](https://files.waveshare.com/wiki/ESP32-P4-WIFI6/ESP32-P4-WIFI6-datasheet.pdf) shows ES8311 on SDA 7 and SCL 8, with MCLK 13, BCLK 12, WS 10, microphone input 11 and playback output 9. GPIO53 stays low to disable the speaker amplifier. The input channel is the left slot. Set GPIO11 explicitly to input with pull-up after configuring I2S. Otherwise this unit returned zeros on both channels.

Keep the IDF RAM build with cache support. Pure RAM mode rejects P4 DMA allocations. The extra heap reservation protects startup metadata in this version of the P4 RAM linker script.

On COM18 the live test delivered all 128,000 bytes with zero clipped samples. The 740 Hz reference was the strongest tone during the quarter-second starting at 3.0 s. Windows playback was invoked at +5.000 s. Output-device latency is additional.
