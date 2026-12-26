# miniframework

A Rust and Angular framework for web apps that run entirely on an ESP32 board. The board serves the site and its API
over HTTP, HTTPS and HTTP/2, and the same app runs on a PC while you develop it.

It is for household apps with a handful of users, on boards with as little as 2 MB of PSRAM. Fifteen apps use it.
It isn't published to crates.io or npm.

## What you get

- **One connection loop for all three transports**, with fixed limits on connections, buffers and unsent data. TLS
  handshakes run on their own task, and returning browsers skip most of the handshake.
- **Five wire formats from one declaration.** `message!` gives a struct plus JSON, MessagePack, CBOR, compact CBOR
  and protobuf. The client picks, and the board publishes the schema.
- **Static sites from flash**, compressed at build time.
- **Board services:** Wi-Fi with retries, clock, mDNS, a key-value store, data partitions and an HTTP client, all with
  PC equivalents.
- **A board that explains itself:** its own log at `/api/v1/log.txt`, memory and connection figures at `/api/v1/sys`,
  crash reports, and a status light that blinks the step that failed.
- **Safe updates** that check the chip, the board's MAC and its layout, write only the app, and can be undone.
- **`miniframework-ng`**, an Angular library that decodes every format and times every call.

Optional Cargo features add browser sessions, OAuth sign-in, PIN sign-in,
[rate limits and job queues](docs/RESOURCE_PROTECTION.md), [health checks](spec/OPS.md), [signed updates over
Wi-Fi](spec/OTA.md) and a [Wi-Fi setup page](docs/WIFI_SETUP.md).

## Install

With Rust, Node.js 24, `make` and Bash:

```sh
git clone https://github.com/matthewdeanmartin/microcontroller
cd microcontroller/miniframework/web && npm ci
cd .. && make run-bundle
```

Open http://127.0.0.1:8080 and sign in with the password `admin`. This is [housemetrics](apps/housemetrics/), the
reference app. To send it some fake sensor readings (needs [uv](https://docs.astral.sh/uv/)):

```sh
cd bench && uv run writer --url http://127.0.0.1:8080 --token admin --backfill 1d --live
```

[Install an app](docs/INSTALL.md) covers certificates, Wi-Fi and boards.

## Use it in your app

Declare a message and answer a route:

```rust
message! {
    /// What the board knows about one plant.
    pub struct Plant {
        1 id: u32,
        2 name: String,
        3 moisture: f32,
    }
}

// in App::route
("GET", "/api/v1/plants") => reply.wire(req, &PlantList { plants: self.plants() }),
```

Start by copying housemetrics, as [the recipes](docs/RECIPES.md) describe, and depend on the crate by path or git:

```toml
miniframework = { git = "https://github.com/matthewdeanmartin/microcontroller", branch = "main" }
```

| Guide | For |
|---|---|
| [Recipes](docs/RECIPES.md) | New apps, routes, storage, transports, tests |
| [Install an app](docs/INSTALL.md) | PC, certificates, first board |
| [Working on a board](docs/BOARDS.md) | Update, undo, probe, boot log |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Browsers that can't reach a board |
| [Format measurements](docs/FORMATS.md) | Is JSON a bad choice on a board? |

## Layout

| Path | What |
|---|---|
| `crates/miniframework/` | The crate |
| `crates/miniframework-build/` | What apps' build scripts share |
| `web/` | The Angular workspace: `miniframework-ng` and two apps' sites |
| `apps/` | Apps that share this Makefile and workspace |
| `tools/` | Certificates, firmware builds, `board.mk`, `boardsafe` |
| `bench/` | Benchmarks and browser smoke tests |

## Prior art

- **[esp-idf-svc](https://github.com/esp-rs/esp-idf-svc)** has an HTTP server that wraps ESP-IDF's. miniframework uses
  the crate for board services but brings its own connection loop, to share one memory budget across transports.
- **[picoserve](https://github.com/sammhicks/picoserve) and [edge-net](https://github.com/ivmarkov/edge-net)** are async
  Rust servers that need no operating system. Prefer them for small, bare-metal APIs.
- **[ESPAsyncWebServer](https://github.com/ESP32Async/ESPAsyncWebServer)** is the usual choice with Arduino and C++.
- **[Mongoose](https://mongoose.ws/)** is a mature C library that also covers HTTP, TLS and updates.
- **[ESPHome](https://esphome.io/)** needs no code at all, and suits sensors and switches better than custom apps.

The connection loop came from [NanaCoin](https://github.com/matthewdeanmartin/nanacoin), and the household certificates
from [mastomini](https://github.com/matthewdeanmartin/mastomini).

## Limits

- **For a home network only**, not the internet.
- One loop serves every connection, so a slow handler delays everyone. Move slow work to a queue.
- A board's flash holds the Wi-Fi password and TLS key unencrypted.
- The API still changes without notice. Stored data and message numbers don't.
- Firmware builds are only tested on Windows.
