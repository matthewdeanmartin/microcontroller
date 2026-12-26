# traefik

Lets several apps on this Windows PC share port 443 for the rest of the house. It runs
[Traefik](https://traefik.io/traefik/), which looks at the name a browser or board asks for and passes the
connection to the right app.

## Do you need it?

**A site only this PC uses doesn't need the proxy.** Give it its own loopback address and it can have port 443 to
itself. Windows allows one listener per address *and* port, and all of `127.0.0.0/8` is this PC, so there are
millions of free addresses.

1. Choose an unused one from the table.
2. Point a name at it in `C:\Windows\System32\drivers\etc\hosts`: `127.0.0.6 example.local`
3. Listen on that address, never on `0.0.0.0:443`, which claims port 443 on every address at once.

| Address | Site |
|---|---|
| `127.0.0.1` | ghost |
| `127.0.0.2` | goodbot.local |
| `127.0.0.3` | nullpointer.local |
| `127.0.0.4` | paipi.local |
| `127.0.0.5` | lifecoach.local |

The hosts file only does the naming, and only on this PC. The addresses themselves are built in.

**An app that phones, boards or other PCs use does need it**, because this PC has one address on the home network.
Those devices find the name through mDNS, which each app announces for itself.

## Install

You need Windows, Git Bash, `make` and [uv](https://docs.astral.sh/uv/).

1. Replace the author's apps in [`routes.yml`](routes.yml) with your own.
2. Run this once from an administrator Git Bash:

   ```sh
   cd apps/traefik
   make install
   make status     # does each name reach its app?
   ```

It downloads Traefik, checks it against a pinned checksum, adds a firewall rule and starts the proxy now and at every
sign-in. If it can't tell which network is home, name it: `make install LAN=192.168.1.0/24`. `make remove` undoes it.

## Use

To add an app:

1. Have the app serve HTTPS with its own certificate on a loopback address, and announce its name over mDNS.
2. Add a router and a service to [`routes.yml`](routes.yml). Traefik rereads the file by itself.
3. Run `make status`.

## Prior art

- **[Caddy](https://caddyserver.com/)** is a friendlier proxy if it can hold the certificates itself. Passing encrypted
  traffic through by name needs a plugin, and Traefik has it built in.
- **[Nginx Proxy Manager](https://nginxproxymanager.com/)** has a web page for the same job and runs in Docker.
- Neither knows about loopback addresses, which are often all you need.

## Limits

- Windows only.

- **The proxy holds no keys.** It never decrypts anything, so each app keeps its own certificate.
- **Only list apps that make strangers sign in.** Everyone who comes through looks like a visitor from this PC, so
  an app that trusts local visitors would trust the whole house. That is why NullPointer is reached on its hub port,
  4320, and never on `127.0.0.3:443`.
- **Connections without a name go to Kotodama.** Tsuku connects by IP address, and only one app can be the default.
- It listens only on the home address and follows it when it changes. The firewall rule admits only the home subnet,
  on networks Windows calls Private.
- The program, its log and the home network setting are in `~/.traefik`.
- To upgrade, change `VERSION` and `ZIP_SHA256` in `proxy.py` together, then run `make install`.
