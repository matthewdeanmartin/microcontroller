# Trusted Devices and Transfer Manager · Sprints 30 and 31

From Git Bash in `thumbos`, run `make manager`. Use **Trusted Devices** or **Transfers** on the toolbar. Both tools open in their own windows. They target Chonkster and leave HouseMetrics, remoteStorage and SRE sign-in unchanged.

## 30 · Pair a browser

1. On the owner PC, run `make devices`. Keep the window open.
2. Connect the phone or laptop to the household network. Follow the [local certificate setup](wifi.md#browse-directly-from-a-phone-or-a-laptop). The device must resolve `chonkster.local` and trust the public CA certificate. Never copy a token file or server private key to the phone.
3. Open [Pair this browser](https://chonkster.local:8443/pair). Enter a short recognizable name. Leave the page open and compare the eight digits to the request on the desktop.
4. Choose **Review** for the matching request. Select or type the account name, select a permission and approve only if both codes match. Select **matt** to enable the restricted roles. The default is shared media. Choose **matt · Restricted media + SD reader** for a personal browser.
5. The browser opens a choice of authorized tools. Bookmark the pairing page to return to that menu. Use **Forget this browser** there or **Revoke** on the PC to remove that browser.

![Pairing page at phone width](pair-phone.png)

| Permission | Media Player | File Manager |
|---|---|---|
| matt | Restricted | SD reader |
| matt-edit | Restricted | SD editor |
| viewer | Shared | No access |
| sd or sd-edit | No access | SD reader or editor |
| flash or flash-edit | No access | Flash reader or editor |

The browser generates a random 32-byte key. The desktop uses its own local owner credential to approve requests. Pending requests expire after five minutes and disappear on restart. Up to eight can wait and sixteen browsers can be registered. Approved records contain a key digest, device name, account and permission in `/ssd/Devices`, outside the managed file trees. A browser keeps its grant in a Secure, HttpOnly, SameSite=Strict cookie with a 180-day lifetime. Clearing cookies leaves the record on the board until revoked. A copied credential works from another device. Pairing identifies a browser profile. It cannot establish who is using that profile.

A paired browser cannot approve other devices, open native Shoji, use the media uploader, or change volume controls. SD editors can still add files to the shared Media folder. Revocation applies to subsequent requests. It does not recall downloads, terminate a response in progress or revoke independent Basic credentials already saved in the browser. Use a fresh browser profile when testing. File contents on the SD card remain plaintext. Keep the PC’s `.local/media` folder private.

[Sprint 44](sprints-39-47.md) added account-wide revocation. Each approved browser has a separate role. Review the account name before selecting **Revoke every browser belonging to this account**.

## 31 · Copy files from Windows

![Transfer Manager](transfers.png)

Run `make transfers`. Select a destination **before** adding files. Drop files from Explorer or click **Add files**. Each row keeps its destination. Changing the selector affects subsequent additions. Choose **Start queue** and leave the window open. The utility works through one upload at a time.

| Destination | Transport | Retry behavior |
|---|---|---|
| matt · Restricted | HTTPS or USB | Resume staged video by digest and offset |
| Public · Media | HTTPS or USB | Resume into the shared Media folder |
| SD or Flash | HTTPS | Restart the ordinary upload at the drive root |

The initial destination is Restricted. Titles there stay hidden until you check **Show titles**. Other destinations are visible to authorized users of that volume or library. The Windows file picker and the source folder can still show filenames. Use File Manager for subfolders, downloads and flash-to-SD copies.

* **Pause** stops the queue after the worker reaches a cancellation point. Select the item and use **Resume / Retry** to restart. **Cancel selected** skips that row and lets the other rows proceed. Verification already in progress may finish. Check the final row state.
* **Clear finished** removes completed or cancelled rows from the window. [Sprint 41](sprints-39-47.md) saves the queue in `%LOCALAPPDATA%\thumbOS\transfers.json`, including full source paths in plaintext. Restarting the app restores rows without starting work. Use **Resume / Retry** for paused items. Media resumes from staged data. Ordinary uploads start over. **Remove** forgets the selected inactive row. Partial media consumes staging space until completed. Closing an active queue requests a pause first.
* Media sync checks SHA-256 on SD before publishing. An identical existing file counts as verified. Ordinary uploads check the received byte count and SHA-256. Neither path overwrites an existing different file. The maximum is 2,147,483,647 bytes per file. Empty media is skipped.
* USB is exclusive. Close the serial bridge first. Use Wi-Fi for the display during a USB transfer. Keep the cable connected, avoid playback during uploads and wait for verification before ejecting or flashing. The CLI equivalent for the restricted library is `make media-sync-usb`. Both transports share the same upload logic and staged offsets. USB also checks each packet in memory before passing it to the SD writer. Its fixed 921,600 baud avoids changing the Windows adapter speed. The default USB block is 128 KiB. Set `MEDIA_BATCH_KIB` from 32 through 4096 to tune block size.

## Checks

Run `make check` for the Rust suites. With Playwright available on `NODE_PATH`, use `cargo test --locked --test pairing -- --ignored` for the browser flow through the real pairing handler on a temporary store. The fixture supplies the HTTP transport and uses no board credentials. After deploying, `node tests/pair.cjs --live` creates a temporary pairing on Chonkster, checks SD read access and flash denial, then revokes that registration. The test compares the generated request name and code before approval. It does not print titles or credentials.

## Test results · December 19, 2026

The desktop build passed formatting, Clippy and 46 default tests. The build without desktop features passed 26 tests. In an additional browser run, a 390 px Chromium window requested approval, received its cookie, retained the grant after reload and returned to the request page after revocation. That test ran against the shared Rust handler on a temporary store. A separate HTTP transfer test interrupted an 81,019-byte synthetic video at 32,768 bytes, resumed from the confirmed offset, compared the final content and verified a repeat upload without sending another block. The shared media directory stayed empty.

The 1,424,368-byte P4 application image fit the existing partition. This was a build check. See the [deployment log](p4.md) for images actually flashed and verified. A higher-speed USB experiment stalled the Windows COM4 driver. The current uploader and firmware use the existing 921,600 baud setting throughout. After the cable was reconnected, the live Chromium test paired a temporary browser on the P4, verified the SD reader and media grants, checked that flash and owner access were denied, then revoked the browser. The shared video resumed over USB from 52,428,800 bytes after an app-only firmware update, then passed the board’s full SHA-256 check.
