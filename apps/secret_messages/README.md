# secret_messages

A pastebin for one household, on an ESP32 board running MicroPython. You sign in, read the messages meant for you and write
one back.

Each private message is encrypted so that only the people it was written for can read it. The board stores no way to read
it without one of their passwords.

## Install

On a PC, with Python 3 and nothing else:

```sh
cd apps/secret_messages
python dev_server.py        # http://localhost:8000
```

Sign in as `alice` / `wonderland` or `bob` / `builder`. Alice has left Bob a message.

For a board, copy `config_example.py` to `config.py` and add your Wi-Fi. An
[S2 Mini](../../boards/BOARD_SKILL_ESP32_S2_MINI.md) is enough. In PowerShell:

```powershell
.\flash_micropython.ps1      # once, on a new board
.\deploy.ps1 -Port COMn      # every time you change the code
```

Then open http://secrets.local. The [MicroPython guide](../../docs/micropython/index.md) explains ports and first-time
setup.

## Use

- Write a message for everyone, or choose who may read it.
- **Tell them on Mastodon** sends a direct message with a link. The link opens only at home, and the text of the message
  never leaves the board.
- The **Board** tab shows signal, memory and uptime.

**Change the accounts before you use it for real.** They are in `store.py`, and those passwords are public.

[How the encryption works](../../docs/secret_messages/encryption.md) ·
[Mastodon](../../docs/secret_messages/mastodon.md) · [Running it](../../docs/secret_messages/running.md)

To work on it, start with `app.py`. `python test_app.py` and `node test_notify.mjs` run the tests.

## Prior art

- **[PrivateBin](https://privatebin.info/)** and **[Yopass](https://yopass.se/)** encrypt in the browser, so the server
  never sees the text. That is a stronger design, and both work over the internet. Use one of them for real secrets.
- secret_messages encrypts on the board instead. In return it has household accounts, and no links to pass around.

## Limits

- **Passwords cross your Wi-Fi unencrypted**, because it uses plain HTTP. Treat it as private from housemates, not from
  someone capturing traffic.
- **A restart deletes every message.** They are only in memory, and it keeps the newest 50.
- It answers one request at a time, and signing in takes about 0.6 seconds.
