# Neonleaf deployment log

What was installed on the reader, and what was checked.

## Latest framework, December 25, 2026

App-only update over COM16, app and framework `1e30770087`, 2,223,712 bytes. USB status showed the same 5 books, page 16 and card as before.
Wi-Fi was out of range, so the network probe did not run.

## Commissioning on 20 December 2026

COM16, MAC `28:84:85:88:ce:28`. The app-only image was 1,747,360 bytes. The verified SHA-256 was `281262a35d4a89e8b80de1681948846e07312a9a48769111c6b6b696e73519de`. The touch controller reported 0xB6 and the frame counter advanced when a 1,902-byte story was uploaded in two chunks over USB. After reset all three titles remained on the shelf. The six host tests, browser regression and Shoji guest-screen test passed against the local service. The desk Wi-Fi scan saw the target at -91 dBm and the device had no IP at the last check. Physical taps and a live HTTPS connection still need confirmation.

## Remembered browsers and clock update

On December 20 the guarded COM16 update installed a 1,795,712-byte image with SHA-256 `c50d685a6792cacd3fefee7a5868ac0bd64f7dbbad7fd9d2c8570446e8f28539`. The 3 MiB active slot has 1,350,016 bytes of headroom. The second slot retains a previous app. The 7 MB import limit is a separate storage budget.

All ten Rust tests, Chromium restarts, revocation and the Shoji public screen passed on loopback. A hardware reset retained the three books. On USB, the clock advanced 54 frames and recorded 54 new accelerometer samples in approximately five seconds. Touch chip ID was 0xB6. The desk network remained out of reach so the persisted browser cookie test used the simulator.

## Honya hardware verification on December 21, 2026

The guarded COM16 app-only upload verified SHA-256 `d7ee3c22cc60a7a4fab60070af3a45c0c6a6d06a25ea16ad1c93f832fcb027f3` at offset 0x10000, 2,194,096 bytes. The card reported 62,534,975,488 bytes of raw capacity. With no Wi-Fi IP, the Windows helper downloaded The Yellow Wallpaper and Pride and Prejudice, sent them over USB, and backed up the shelf. A remove and restore test of The Yellow Wallpaper recovered its normalized text digest and cover. Pride and Prejudice took about 35 seconds from download to shelf and produced 62 contents entries. A later reboot retained the five shelf entries and both optional font packs. Standard Ebooks was checked through EPUB extraction and cover conversion. The article extractor and catalog details were tested against live sites.

The 15 Rust tests and Chromium simulator checks cover the menus, layouts, gestures, storage, pairing and reporting. Physical swipes, visual orientation and an overnight cover change still need hands-on observation. The automatic cover threshold was exercised with synthetic covers. Direct board HTTPS could not be tested from the desk.

## Presets and wireless checks on December 21, 2026

The COM16 application image at 0x10000 verified as SHA-256 `ca6048b13195d0476a25606a58d5ca7406e19aab820ede6ce66598273d94a65e`. The new firmware kept the five shelf entries and 62,534,975,488-byte card. The main task now serves requests and the TLS worker uses PSRAM. This avoids a startup allocation failure that left USB and the display working while the server was offline.

The physical reader ran two hotspot start/stop cycles over authenticated USB. Windows saw Neonleaf-CE28 at 86% with WPA2/CCMP. The firmware checks the live AP interface at 192.168.4.1 before reporting success. The PC stayed on household Wi-Fi, so this checks the beacon and radio changes only. In Honya, a failed Wi-Fi request at the desk recovered by selecting USB. Chromium displayed all eight presets on the connected reader with no overflow at 375 px. Seventeen Rust tests and the simulator browser checks passed.

Honya reuses a pinned TLS connection for consecutive import, export and font chunks. It discards the connection on a target change or after five seconds idle at the next request. A loopback TLS test sent thirteen requests over two target addresses with two handshakes. This does not measure over-the-air speed.

**api.md.** The December 20 app-only update verified as `e696e0e98fa51adfb3c9c0e27032181ba2874463ba91bbb6444d89f7ed3134ae`. All 11 Rust tests, including the measured positions and a mirrored tilt, plus browser and Shoji checks passed. The device retained its three books and reading position after reboot.
