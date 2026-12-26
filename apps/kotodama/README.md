# Kotodama · 言霊

Gives the boards in a house a voice. They send a line of text, and a Windows PC says it aloud through its own speakers.

It uses the voices built into Windows. Nothing goes to the cloud, and it never listens. *Kotodama* is Japanese for the
spirit in words.

## Install

You need Windows with speakers, on a home network that Windows calls **Private**, and Rust, PowerShell 7, Python 3 and Git
Bash. [Create a certificate authority](../../miniframework/docs/INSTALL.md#make-a-certificate-authority) first.

```sh
cd apps/kotodama
make install        # builds it, makes its keys, and starts it now and at every sign-in
make open           # opens the control panel
```

`make remove` takes it out again and leaves its settings.

## Use

- **Send** speaks a line. **Preview aloud** ignores quiet hours.
- **Mixer** sets a voice for each app, the volume, and quiet hours. The default is 10 PM to 8 AM.
- `make mute`, `make unmute` and `make hush` work from the command line. `hush` stops what is being said.
- **From a phone:** run `make pair` for a code, then open https://kotodama.local.

To speak from your own program, send a line with that app's key:

```http
POST /api/v1/speak
Authorization: Bearer <key>
Content-Type: application/json

{"text":"The laundry is done."}
```

[API](docs/api.md) · [Running it](docs/operations.md)

## Prior art

- **[Piper](https://github.com/OHF-Voice/piper1-gpl)** sounds much more natural and also runs locally. It makes audio
  but leaves the queue, the quiet hours and the permissions to you.
- **[Home Assistant](https://www.home-assistant.io/voice_control/)** can speak through many speakers around a house.
  Use it if you already run it.

## Limits

- **Don't use it for alarms.** Messages can be muted, dropped or late. A receipt means "accepted", not "heard".
- One PC, one room, and only while someone is signed in to Windows.
- A line is at most 240 characters. Eight can wait, and each expires after 90 seconds.
- Everyone who is paired can see the last 48 messages, so don't send secrets.
- It needs port 443 on the PC's network address. If something else has it, use the [proxy](../traefik/).
