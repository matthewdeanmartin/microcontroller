# mailbox

Lets people on the internet use a board that is never on the internet.

A web page leaves a message in the mailbox. The board, which only makes outbound connections, collects it when it is
ready and leaves an answer. A crowd makes the queue longer, but it can't overload the board. The mailbox is one
[Cloudflare Worker](https://developers.cloudflare.com/workers/) with a small database for each app.

```text
page ── POST messages ──► mailbox ◄── POST sync ── board
     ◄─ GET messages ────         ── messages ──►
```

[Party](https://github.com/matthewdeanmartin/partylocal) uses it to take RSVPs from people outside the house.

## Install

You need Node.js 26, `make` and Bash. To try it on your PC:

```sh
cd apps/mailbox
make install
make dev          # http://127.0.0.1:8788, with throwaway keys
make smoke        # in a second shell: plays a person and a board
```

[DEPLOY.md](DEPLOY.md) puts it on your own Cloudflare account. **Set a spending limit first**, because paid accounts have
none by default.

## Use

A page sends a message and asks for it later:

| Status | Show people |
|---|---|
| `queued` | Waiting for the board |
| `collected` | The board has it and hasn't answered yet |
| `done`, `refused` | The board's answer |
| `expired` | Not collected within 7 days, so it didn't happen |
| `no_answer` | Collected but never answered. **It may have happened** |

Every reply says when the board was last seen and how long to wait before asking again. Please respect it: impatient
pages are the main running cost.

[API, rules for the board, and security](docs/api.md)

## Prior art

- **An [MQTT broker](https://mosquitto.org/)** solves the same problem for devices that can stay connected. The mailbox
  suits a board that connects now and then, and needs no server of your own.
- **[ntfy](https://ntfy.sh/)** is simpler for one-way notifications.
- **[smee.io](https://smee.io/)** forwards webhooks to a machine behind a firewall, for development.
- **A tunnel**, such as Cloudflare's, makes the board itself reachable. This exists to avoid that.

## Limits

- **Cloudflare can read messages** unless your app encrypts them, and whoever holds the key could forge one. Sign your
  messages, as the [API guide](docs/api.md#security) explains. Never send a PIN or password.
- Messages can arrive twice. The board has to recognise repeats.
- 1 KB per message, 20 an hour per person, and 1,000 waiting per app.
- Everything is deleted 7 days after it is answered or expires.
