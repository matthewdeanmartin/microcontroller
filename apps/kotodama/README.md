# Kotodama · 言霊

Kotodama gives the household boards a voice through a Windows PC. The Rust service runs in the signed-in user's audio session, serves its browser and Shoji screens over household HTTPS, and speaks locally using Windows SAPI. There is no cloud inference, audio upload, transcription or microphone access here.

[No-solder shopping list](spec/shopping.md) · [Tsuku](../tsukumogami/README.md) · [Kikimimi](../kikimimi/README.md)

## Use it

From the microcontroller repository root in Git Bash, run

```bash
make -C apps/kotodama open
```

The launcher gets a one-time code over authenticated loopback HTTPS and opens the [Windows panel](https://127.0.0.1:9443/). The code travels in a URL fragment and is removed immediately. For another household device, visit [kotodama.local](https://kotodama.local/) or use the private Wi-Fi IP on port 443. The device needs to trust the household CA. Run `make -C apps/kotodama pair` on the host for a code. Each code lasts three minutes, allows five guesses and works once. Only the newest code works. Sessions expire after twelve hours, sign-out or restart.

- **Send** queues one short line. Quiet hours start at 10 PM and end at 8 AM on the Windows clock. Muted and quiet messages are marked in history and never play automatically later.
- **Preview aloud** deliberately bypasses quiet hours for a paired person. Mute always wins. The volume slider controls the speech engine only. The existing Windows mute and volume settings remain in effect.
- **Mixer** sets the room, per-app voices, volume and schedule. Set both hours equal to disable quiet hours. Changes survive a restart. **Stop queue** cancels active and pending work.
- **Recently sent** holds the last 48 messages in RAM for inspection and manual replay. Do not send secrets. All paired users share this view.
- **Shoji** users can open Kotodama in Program Manager or run `make -C apps/kotodama shoji` with the desktop client built. The server publishes both its sign-in form and controls. Discovery advertises `_https._tcp.local.` on the configured home interface. A manual origin works when mDNS is unavailable.

### Tsuku and Ears

In Tsuku's paired web journal or Shoji, use **Speak through Kotodama**. The P4 submits only the line you enter over HTTPS to the fixed household address. This works independently of the USB panel. The agent cannot choose a recipient or address and receives no speech credentials. There is no automatic reading of private journal entries.

Ears can also speak fixed responses to the time, timer, connectivity, notification and test commands. Use **Speak replies via Kotodama** in the USB panel. Experimental alarm detection keeps its existing independent routes. This is a convenience system with no guaranteed delivery. It is unsuitable for emergencies.

To provision a replacement Tsuku speech credential, use `python -X utf8 apps/kotodama/tsuku.py connect` on the owner PC. It verifies the Kotodama LAN certificate and transfers its private IPv4 address and the Tsuku speech key over the existing pinned HTTPS owner channel, for storage in the board's unencrypted NVS. Use `disconnect` to clear it on the board, or `test` for a fixed announcement. If name resolution fails on Windows set `TSUKU_IP` to the board's current private IP. Server certificates are still verified. The P4 can time out resolving .local, so the paired address uses the certificate’s IP entry. Reserve the PC’s address in the router if possible. After a host address change, reissue the Kotodama leaf for the new address, restart the service and run connect again.

## Service operation

```bash
make -C apps/kotodama status
make -C apps/kotodama hush
make -C apps/kotodama mute
make -C apps/kotodama unmute
make -C apps/kotodama stop
make -C apps/kotodama start
```

- `make -C apps/kotodama install` provisions credentials and a leaf certificate, builds an optimized executable, installs the limited interactive **Kotodama** scheduled task, and starts it now. Windows sign-in is the trigger. Sign-out ends the audio session. There is no dependency on Ghost's process, ports or secrets.
- `make -C apps/kotodama remove` stops and unregisters that task. The local settings, credentials and certificate remain. Keep `.local/` and `certs/` private. Service errors go to `.local/service.log`.
- The machine uses Rust, Git Bash, PowerShell 7, Windows desktop voices, Python 3.12 and the existing household CA. The setup script selects the Windows private Wi-Fi profile at install time. The supervisor checks it every 20 seconds and restarts the listener after an address change. The local URL uses 127.0.0.1 port 9443. LAN HTTPS binds only the selected private address on 443. If another app needs that port too, run the [proxy](../traefik/README.md) and set `"proxy": true` in `.local/network.json`. Kotodama then only announces its name, and the proxy passes connections to port 9443. The certificate covers the original IP, kotodama.local, kotodama.localhost and loopback. After DHCP changes use the DNS name or reissue the leaf before using a new IP directly. Keep the CA and other applications' keys intact.
- Only one room and Windows audio output are active on this installation. The room field checks destination names. Sending to a different room needs a separate endpoint. Pi playback, direct P4 speaker playback, and automatic announcements from other apps are future work.

## For other apps

Read `/.well-known/miniframework` and follow the `speak`, `shoji`, and `health` links. Do not trust a discovered hostname with a key until you have matched it to the intended service and verified TLS. The HTTPS API uses `Authorization: Bearer <app-specific key>` and `Content-Type: application/json`. Provision each application with its own token from the ignored host directory. Tokens exist for Tsuku, HouseMetrics, SRE, Neonleaf and Home Mail. They can submit speech only. Rotate a token by replacing its file with a new 32-byte random hex value, restarting the service and updating only the affected client. Keep the owner token local.

```http
POST /api/v1/speak
Content-Type: application/json
Authorization: Bearer <speech key>

{"text":"The laundry is done.","room":"Study"}
```

Room is optional. The service derives the sender from its token. Only SRE and paired operators can raise queue priority. No application key can preview, override quiet hours, change settings or inspect history. The server accepts one line of up to 240 characters and returns a receipt. A queued receipt confirms acceptance, not that sound was audible. Identical recent requests are deduplicated for eight seconds. The queue holds eight waiting items and expires stale items after 90 seconds. SAPI receives literal text. The wake phrase is filtered to reduce feedback, not to provide authentication or acoustic echo cancellation.

## Tests

`make -C apps/kotodama test` runs offline queue tests. `make -C apps/kotodama check` exercises the installed service using one temporary pairing, without playback. `uv run --with playwright==1.63.0 python -X utf8 browser_test.py` from this folder checks browser pairing, mobile layout and sign-out. Both pairing tests invalidate an unused pairing code. Run `target/release/kotodama.exe render-test` after setup to synthesize fixed test files in the ignored local directory without playing them through the room.
