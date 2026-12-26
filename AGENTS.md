# Agent notes: microcontroller

ESP32 household boards, the framework they share, and a few programs for the PC beside them.

| Folder | What goes there |
|---|---|
| `miniframework/` | The Rust and Angular framework. Five sibling repos build against this path, so it doesn't move |
| `thumbos/` | The Windows desktop, Shoji and the Chonkster file server. Sibling repos use this path too |
| `apps/` | Substantial apps, each with its own README and AGENTS.md |
| `demos/` | Small experiments |
| `boards/` | One page per board model, for anyone who owns one. The owner's own boards are in `my-boards.md` |
| `spec/` | Ideas that cross projects. A project's plans and roadmaps go in its own `spec/` |
| `docs/` | The MkDocs site |
| `archive/` | Retired code. Don't build on it |

## Writing docs

READMEs and guides are for strangers: what it is, how to install it, how to use it, and prior art. Score a README with
[the rubric](spec/readme-rubric.md) after you change it. **Status reports, receipts, sprint notes and messages to the
owner go in the project's `spec/`**, never in a README or `docs/`.

## Several apps share this PC

This is a home lab, not a server per app. Never assume that an app owns the machine, or that port 443 is taken
because something else uses it.

- **Give each local HTTPS site its own loopback address on port 443**, such as `127.0.0.6`, with a name in the hosts
  file. This is the preferred way. The addresses in use are listed in [`apps/traefik`](apps/traefik/README.md).
- **Never listen on `0.0.0.0:443` or on the PC's home-network address.** The proxy in `apps/traefik` owns that one.
- An app that other devices use gets a route there and does its own sign-in.
