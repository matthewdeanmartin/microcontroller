# thumbOS

A retro Windows desktop for tiny computers. ESP32 boards describe their own screens, and a program on your PC draws them
as real windows in the style of Windows 1 to 95, Turbo Vision or Norton Commander.

![A HouseMetrics window over Program Manager in the Windows 95 style](docs/fusuma.png)

| Part | What it is |
|---|---|
| **Fusuma** | The Windows desktop. It finds boards on your network and opens their apps |
| **Shoji** | The protocol. A board sends one JSON document, and the desktop turns it into controls |
| **[`shoji-ui`](shoji-ui/)** | The Rust crate a [miniframework](../miniframework/) app uses to describe a screen |
| **Chonkster** | A file and media server for an [ESP32-P4](../boards/BOARD_SKILL_ESP32_P4_WIFI6.md) with an SD card |

## Install

You need Windows, Git Bash, `make`, and [Rust](https://rustup.rs/) with the MSVC build tools. No board is needed:

```sh
git clone https://github.com/matthewdeanmartin/microcontroller
cd microcontroller/thumbos
make run          # a simulated board and its File Manager
```

For the whole desktop:

```sh
make manager
```

It looks for boards that announce themselves over HTTPS, so they need a certificate your PC trusts. See
[Install an app](../miniframework/docs/INSTALL.md). Only the simulator works on a PC with no boards.

## Use

1. In **Program Manager**, choose **Discover**. Boards that answer turn green.
2. Double-click one to open it.
3. Arrange the windows and choose **Save desktop** to get them back next time.

| Key | Action |
|---|---|
| F10 | Program menu |
| Ctrl+1 to Ctrl+7 | Change the style |
| Ctrl+Tab | Next window |
| F11 | Full screen |

## Give your own board a window

Serve a document like this over HTTPS and link to it from `/.well-known/miniframework`. The desktop needs no changes.

```json
{
  "schema": "shoji.ui/1",
  "heading": "Garden",
  "controls": [
    {"kind": "text", "label": "Greenhouse", "value": "22 °C"}
  ]
}
```

[Board-served screens](docs/board-served.md) has the rest.

## Guides

| | |
|---|---|
| **Desktop** | [Tour](docs/fusuma.md) · [Program Manager](docs/program-manager.md) · [Styles](docs/styles.md) · [Text-mode styles](docs/dos.md) · [Accessories](docs/accessories.md) |
| **Household apps** | [Party, mail, bots and more](docs/household-apps.md) · [HouseMetrics](docs/metrics.md) · [All the boards](docs/household-boards.md) |
| **Chonkster** | [On the board](docs/p4.md) · [Wi-Fi](docs/wifi.md) · [Media player](docs/media.md) · [Storage and REST](docs/storage.md) · [Pairing and transfers](docs/devices.md) · [Tools and app SDK](docs/chonkster-tools.md) |
| **Under the hood** | [Simulator](docs/simulator.md) · [File Manager protocol](docs/protocol.md) · [Compared with a browser](docs/browser.md) · [Design](spec/design.md) |

## Prior art

- **[X](https://www.x.org/wiki/)** also splits an app from its display. X sends drawing commands. Shoji sends whole forms,
  so it works over slow Wi-Fi and the board never handles pixels.
- **[Adaptive Cards](https://adaptivecards.io/)** and **[Hyperview](https://hyperview.org/)** are the closest relatives:
  a server describes a screen as data, and a native client draws it. Both are mature and cross-platform.
- **A web page** is the better choice for most people. Boards here usually serve one too, and
  [this comparison](docs/browser.md) is about when a window helps.

## Limits

- The desktop runs only on Windows.
- **Chonkster's installer is tied to one board**: it checks that unit's backup before the first install. Read
  `scripts/deploy.py` before you adapt it.
- The simulator's local port has no password. Any program on the PC can use it.
- The names are Japanese for the parts of a house: *shoji* are paper screens, and *fusuma* are sliding doors.
