# Household deployment log

What was installed on the household boards in the December 2026 Shoji round. Chonkster's own updates are in
[docs/p4.md](../docs/p4.md).

## December 25, 2026: Chonkster, no change

`make deploy` over COM4 wrote and verified an image identical to the December 20 one (SHA-256 `1627f33a...f91c289`). Chonkster's
firmware doesn't use miniframework, so a framework update has nothing for it.

## December 20, 2026: Chonkster, Issue Tracker, NanaCoin, Merit Ledger

| Device | Verified identity | Result |
| --- | --- | --- |
| Issue Tracker S3 | `a4:cb:8f:d5:21:88` · COM14 | Signed update from ota_1 to ota_0 passed its trial. The one existing issue remained visible. All seven bundled assets and the SRE integration passed. |
| Chonkster P4 | `80:f1:b2:d7:26:0e` · COM4 | App-only write verified at 0x700000. USB and private-CA HTTPS checks passed. Flash responded, SD reported offline and the media index returned 503. No bulk transfer was started. |
| NanaCoin S3 | `ac:a7:04:2c:2c:04` · COM13 | App-only write verified at 0x10000. Both checks showed 11 users, 26 transactions and sequence 127. The balance and all 76 web assets passed the strict probe. |
| Merit Ledger S3 Touch 1.47 | `28:84:85:b1:70:e4` · COM12 | The app-only update passed and the AXS5106L reported its ID. The touch board lacks an RGB status LED. Internal memory, reader and web checks passed. Wi-Fi remained weak at −80 to −83 dBm. |
| Mastomini Bots S3 | `ac:a7:04:2c:38:b8` · COM5 | Already current. Rechecked health, catalogue and authentication boundaries without another write. |

Merit Ledger's original image reported 10,487 bytes of free internal RAM. With a 1 KiB cutoff the server had 57,019 bytes at startup but only 25,143 after opening the precept library. With general allocations preferring PSRAM, the same sequence left 95,359 bytes free with zero failed allocations. The 32 KiB warning threshold stayed unchanged. The tests opened a collection and a reading, requested public practices and loaded the browser entry point. The desktop also verified discovery, the screen and both navigation links.

## December 20, 2026: HouseMetrics, Operations web host, Game Matcher, Bots, Documents

| Board | MAC | Application image |
| --- | --- | ---: |
| HouseMetrics, S2 Mini | `80:65:99:f0:1c:9c` | 1,720,480 B |
| Operations web host, S2 Mini | `80:65:99:f0:7b:68` | 1,463,840 B |
| Game Matcher, C6 LCD | `ac:eb:e6:1e:13:40` | 2,504,624 B |
| Bot Manager, S3 | `ac:a7:04:2c:38:b8` | 2,846,720 B |
| Documents, S3 | `a4:cb:8f:d3:60:38` | 2,423,952 B |

The five USB app writes were hash verified after checking chip identity and layout. Both S3 boards had a confirmed first slot and retained their boot selection. No updater wrote to the partitions holding settings or user records. Windows changed the S2 port numbers during the process. Read the MAC again if Windows assigns a different port. The web host needed a manual reset after the automatic restart.

HouseMetrics holds recent samples in RAM. Before reboot a private local snapshot captured 64 series and 2,150 raw readings in `miniframework/.local/housemetrics-pre-shoji-20261220.json`. The live graphs start again from the reboot. The snapshot is outside version control. Game Matcher has 116,816 bytes remaining in its application partition.

The Windows client followed the advertised catalogue, public controls and health link on each physical device with household CA and hostname checks enabled. Health returned OK on all five. Both S2s passed exact asset and cache checks. The Bots and remoteStorage probes, live chart fetch and legacy document access checks passed. Authenticated paths were tested with local fixtures. See [the screen protocol and read-only test command](../docs/board-served.md).
