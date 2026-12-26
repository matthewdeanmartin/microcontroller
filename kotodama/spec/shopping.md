# A shopping list for Tsuku

**Spend $0 to start.** Kotodama uses the Windows audio device that already worked with the P4 microphone. Buy a speaker only if you want a voice coming from a different spot.

## One thing to look for in the parts box

- [ ] **1 × prewired 8 Ω, 2 W miniature speaker, MX1.25 two-pin plug** for the Waveshare ESP32-P4-WIFI6. Check the bag first. [Waveshare's board kit](https://www.waveshare.com/product/esp32-p4-wifi6.htm) includes a speaker in some bundles. On the [board diagram](https://docs.waveshare.com/ESP32-P4-WIFI6), find speaker header 8 beside the four-pin USB header. The board already contains an amplifier and microphone.
- [ ] **Only if missing**, ask the seller for the matching speaker supplied in the ESP32-P4-WIFI6 kit. Search for `ESP32-P4-WIFI6 MX1.25 2P 8 ohm 2W speaker with cable`. Match the housing, key and pin arrangement before purchase. [Waveshare's Type B](https://www.waveshare.com/8ohm-2w-speaker-b.htm) is listed as PH1.25. I could not verify that plug fits this board. Avoid bare leads, adapter crimping and buying a pack until one fits.

The P4 firmware currently uses the microphone with the amplifier disabled. Playing speech through the P4 speaker will need a playback path in firmware. With Kotodama on Windows you can place the following USB speaker beside Tsuku and use it immediately.

## Easiest no-solder way to put the voice near Tsuku

- [ ] **1 × [Adafruit Mini External USB Stereo Speaker, product 3369](https://www.adafruit.com/product/3369)**, listed at **$12.50** before tax and shipping when checked. One USB cable carries power and audio. It plugs into the mini PC or Pi. The cable is about 46 inches. Select it as the Windows playback device and restart Kotodama after changing outputs.
- [ ] **Optional short USB data cable** if the current cable is too long. Match the PC end and the board's USB-C programming port. Keep the existing known-good cable if it reaches. With flaky hubs, prioritize a direct port for the board.
- [ ] **Optional nonconductive tray or vented case** sized to the actual board. Leave the microphone hole, antenna end, boot and reset buttons accessible. Keep the speaker off the same vibrating surface as the microphone when practical.

## Optional second room with the Raspberry Pi 3 B+

Check your spares before buying. The Pi would need its own audio receiver software. Kotodama's current voice engine runs on Windows.

- [ ] 1 × [official 12.5 W Micro USB supply](https://www.raspberrypi.com/products/micro-usb-power-supply/) for the [Pi 3 B+](https://www.raspberrypi.com/products/raspberry-pi-3-model-b-plus/), 5 V class, 2.5 A. Check the **Micro USB** connector.
- [ ] 1 × [32 GB microSD](https://www.raspberrypi.com/products/sd-cards/?variant=sd-32gb) for Raspberry Pi OS Lite, plus a reader if you lack one.
- [ ] 1 × USB speaker above, **or** powered 3.5 mm speakers, **or** an existing HDMI TV with sound. [Pi audio outputs](https://www.raspberrypi.com/documentation/computers/getting-started.html). The small passive P4 speaker requires an amplifier and cannot be driven directly by the Pi's headphone jack.
- [ ] 1 × Ethernet patch cable if there is a nearby jack. A wired connection is helpful in the weak Wi-Fi part of the house.

No battery, soldering iron, DAC board, second microphone or cloud speech subscription needed.
