# ops_web

Serves the [issue tracker's](../issue_tracker/) website from its own ESP32-S2 Mini. The browser gets the page from this
board and talks to the tracker's board directly.

It is an example of splitting an app over two cheap boards: one with the site, one with the data. The tracker serves the
same site itself, so you don't need this one.

## Install

On a PC, in `miniframework/`:

```sh
(cd web && npm ci)
make run-ops-web        # http://127.0.0.1:8091
```

This makes a certificate, so [create an authority](../../docs/INSTALL.md#make-a-certificate-authority) first. For a
board, follow [Install an app](../../docs/INSTALL.md) with an
[S2 Mini](../../../boards/BOARD_SKILL_ESP32_S2_MINI.md).

## Use

Open `ops.local`. Everything works as it does on the tracker's own address, because the site sends its requests to
`https://ops-api.local`.

The blue light spells `ops_web` in Morse when all is well. A slow blink means it is joining Wi-Fi.

## Prior art

This is the usual split between a static host and an API, as with a CDN in front of a server. It shares that pattern's
two chores: the API has to allow the site's address (CORS), and both need certificates your devices trust.

## Limits

- Your devices have to trust the household certificate even if you open the page over plain HTTP, because the tracker is
  only reached over HTTPS.
- The tracker's address is compiled in. Change it for your own setup.
- It stores nothing, and it isn't a proxy: scripts should call the tracker directly.
- An S2 Mini has no reset chip, so updates need its buttons.
