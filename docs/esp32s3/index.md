# ESP32-S3

A second board, and a different set of problems from the S2.

The S3 is not a revised S2 — it is different silicon with a different bootloader
layout, a second CPU core, a Bluetooth radio the S2 does not have, and on this
particular devkit a USB-to-serial bridge that removes most of what made the S2
tedious.

## The board

| Property | Value |
|----------|-------|
| Chip | ESP32-S3 (QFN56), revision v0.2 |
| Core | **Dual**-core Xtensa LX7 @ 240MHz, plus an LP core |
| Flash | 16MB (quad) |
| PSRAM | **8MB octal**, embedded, AP_3v3 |
| Filesystem | 14.7MB |
| WiFi | 802.11 b/g/n, 2.4GHz only |
| Bluetooth | **BT 5 (LE)** — the S2 has none |
| USB | native USB-OTG **and** a CH343 UART bridge |
| RGB LED | one WS2812 on GPIO48 |
| MAC | `ac:a7:04:2c:2c:04` |

## Two USB ports

The headline difference in day-to-day use. The board exposes two, and they are
not interchangeable:

| Port | VID | Device | Behaviour |
|---|---|---|---|
| COM8 | `1A86` | USB-Enhanced-SERIAL CH343 | **stable** — always present |
| COM10 | `303A` | native USB-CDC on the S3 | moves on every reboot |

The bridge is a separate chip. It enumerates the moment power arrives, no
matter what the S3 is doing, and it can drive BOOT and RESET over RTS/DTR.

Two consequences, both good:

**No buttons.** `esptool` puts the board into the bootloader itself. The
hold-BOOT-tap-RESET sequence that the [S2 docs](../basic_setup/the_board.md)
treat as mandatory is simply not needed here.

**The port does not move.** The S2's defining annoyance — the COM port vanishing
on reset, or disappearing entirely on an empty flash — does not apply to the
bridge port. `flash_micropython.ps1` for the S3 is correspondingly shorter: the
whole re-plug-and-re-detect dance in the S2 version has no reason to exist.

The native port still behaves exactly like the S2's. It is simply avoidable.

!!! warning "MicroPython: use the bridge port for everything"

    Flashing, deploying and the REPL should all target the CH343 port. The
    native port works for the REPL but will change number under you.

The rest of this chapter describes the MicroPython firmware.

## Two ways to brick the flash silently

Both differ from the S2, and neither produces an error at flash time.

### Offset `0x0`, not `0x1000`

The S3 bootloader lives at offset zero. The S2's lives at `0x1000`. Flash S3
firmware at `0x1000` and `esptool` reports complete success, verifies the hash,
and leaves you with a board that never boots.

```powershell
# S2
python -m esptool --chip esp32s2 --port COM6 write-flash -z 0x1000 firmware.bin

# S3
python -m esptool --chip esp32s3 --port COM8 write-flash -z 0x0    firmware.bin
```

### The `SPIRAM_OCT` build

N16R8 means 16MB flash and **8MB octal** PSRAM. MicroPython ships two S3
builds and only one of them knows about octal:

- `ESP32_GENERIC_S3` — assumes quad PSRAM
- `ESP32_GENERIC_S3-SPIRAM_OCT` — **this one**

The wrong build boots perfectly and behaves normally, right up until memory
pressure. The tell is the heap:

```text
plain build   gc.mem_free() ->   167,328     (~167KB)
OCT build     gc.mem_free() -> 8,318,880     (~8.3MB)
```

This board arrived running the plain build on MicroPython 1.19.1, reporting
167KB and 160MHz. It was not faulty — 8MB of PSRAM was sitting there switched
off. Reflashing with the OCT build turned it on:

| | Before | After |
|---|---|---|
| Free heap | 167 KB | **8.32 MB** |
| Filesystem | 6 MB | **14.7 MB** |
| CPU | 160 MHz | **240 MHz** |
| MicroPython | 1.19.1 (2022) | **1.29.0** |

The chip itself will tell you what is actually fitted, which is worth checking
before trusting a listing:

```powershell
python -m esptool --port COM8 --chip esp32s3 flash-id
```

```text
Features: Wi-Fi, BT 5 (LE), Dual Core + LP Core, 240MHz, Embedded PSRAM 8MB (AP_3v3)
Detected flash size: 16MB
```

## The dashboard

[`hello_wifi_s3_py`](https://github.com/matthewdeanmartin/microcontroller/tree/main/demos/hello_wifi_s3_py) serves a live system dashboard.
The design rule is the one the constraint dictates:

**The board serves data. The browser does the work.**

`/api/stats` returns a few hundred bytes of flat JSON. The browser keeps a
60-sample ring buffer, scales the axes, draws the sparklines and formats every
number. The board stores no history at all.

This is not about memory — 8MB is plenty. It is that the board answers **one
request at a time**, so every cycle spent describing itself is a cycle not
spent serving. Cheap JSON keeps that cost near zero, and the history survives
as long as the tab is open, which is as long as anyone is looking.

Charts are hand-drawn SVG with no library. The board cannot reach a CDN, and
on a LAN with no internet neither can the browser.

Polling pauses on a hidden tab. A dashboard left open in a background tab for a
week should not be a load source.

## The RGB LED

One WS2812 on GPIO48 — confirmed from the factory demo that shipped on the
board, preserved at `demos/hello_wifi_s3_py/reference/factory_neopixel_demo.py`
rather than guessed from a datasheet.

| Colour | State |
|---|---|
| white | booting |
| amber, pulsing | joining WiFi |
| green, breathing | serving |
| blue flash | request handled |
| red | WiFi failed |

This fixes the S2's one real ergonomic gap: a board that failed to join the
network looked identical to a working one, and the only way to find out was to
plug in a cable. Now it says so.

## You cannot read the LED

The obvious next thought is to have the status page show what the light is
doing. You cannot — not from the hardware.

WS2812 is a **write-only** protocol. One data line carries timed pulses out to
the LED and there is no return path, so there is no way to ask it what colour
it is displaying. MicroPython's API makes this easy to miss:

```python
np[0] = (7, 3, 0)
np.write()
np[0]              # -> (7, 3, 0)   looks like a read
```

That is not a read. `np[0]` returns MicroPython's own `bytearray`, which
records what was last *sent*. Write to the buffer directly and it will happily
report a colour the LED never showed:

```python
np.buf[0] = 99
bytes(np.buf)      # -> b'c\x07\x00'   the LED is unaware
```

`Pin(48).value()` is no help either — it reads `0`, the idle level of a line
that carries pulses.

### Track what you set instead

So `led.py` remembers its own decisions rather than pretending to read the
light. This is not a workaround so much as the better source: `led.py` is the
thing that *decides* the state, so it is authoritative either way, and it works
on a board whose LED is missing or disabled.

`led.status()` returns the current state, the colour as a CSS hex string, how
long the board has been in that state, a count of transitions, and the last 12
transitions with timestamps. The dashboard paints a dot in the real colour and
lists the history beneath it.

Two details that matter:

**History records transitions, not samples.** `serving()` is called on every
iteration of the request loop; recording each call would bury everything else
in identical entries. Only an actual change of state is appended.

**`request()` is counted, not recorded.** The blue flash fires on every request
and returns to green immediately, so putting it in the history would flood it
with blue/green churn. The count is the useful signal.

The payoff is that the LED's one real weakness goes away. A light tells you
what is happening only while you are looking at it; the dashboard shows the
sequence that occurred while you were not:

```text
serving     @ 4s
connecting  @ 2s
booting     @ 0s
```

`led.py` fails soft throughout — wrong pin, missing LED, driver error — because
the LED is a diagnostic and the web server is the job. A bad pin number costs
you the light, never the page.

## Exhaustive self-description

`sysinfo.py` asks the board everything it can answer, split by how the numbers
behave — because that is what decides how to serve them:

| | Endpoint | Cost | Cadence |
|---|---|---|---|
| **static** | `/api/static` | ~570ms | once per page load |
| **dynamic** | `/api/stats`, `/api/deep` | ~5ms / ~30ms | 2s / 15s |
| **on demand** | `/api/gc`, `/api/pins`, `/api/ntp` | varies | explicit click |

The split matters on a board answering one request at a time. Polling 1.4KB of
immutable build information thirty times a minute is pure waste; fetching it
once and caching it in the browser costs nothing.

### What it can tell you

**Chip** — unique ID (`aca7042c2c04`), clock, `os.uname()`.

**Flash map** — the partition table, which is the board's own answer to "where
did the other 2MB go":

```text
0x009000  nvs            24,576 B
0x00f000  phy_init        4,096 B
0x010000  factory     2,031,616 B   <- the firmware
0x200000  vfs        14,680,064 B   <- your files
```

The dashboard draws this to scale as a stacked bar.

**Build fingerprint** — `MicroPython-1.29.0-xtensa-IDFv5.5.2-with-newlib4.3.0`,
GCC 14.2.0, newlib 4.3.0, `.mpy` format version, byte order, `sys.maxsize`,
import path.

**Capabilities** — which of 45 optional modules this firmware actually shipped,
probed by importing each. 38 present here. More useful than a version number:
it tells you what you can import before you try.

**Per-region heap** — `esp32.idf_heap_info()` exposes the allocator underneath
MicroPython's `gc`. Nine regions, each with a `min_free` high-water mark
recording the worst moment since boot. **That is the number that predicts an
out-of-memory crash**, and nothing else on the board exposes it. The dashboard
also derives a fragmentation figure — what share of free space sits in the
single largest block — because a large allocation can fail with megabytes
nominally free.

**Live pin map** — every GPIO, read now. Pins that raise on construction are
claimed by flash, PSRAM or USB, and that is the useful half of the answer:

```text
readable: 33 of 49
claimed : 22-37          <- octal PSRAM and flash
high    : 0, 20, 43, 44  <- pin 0 is BOOT, unpressed
```

**Web server performance** — the board times its own `route()` calls and keeps
per-path counters plus a ring of recent requests. This is the one latency the
browser cannot measure for itself: the browser's timing includes WiFi
round-trip, so a slow page could be a slow board *or* a weak link. Timing
inside `route()` separates them.

All of it uses fixed-size structures. The per-path dict is capped at 12 keys —
an unbounded dict keyed on request path is a memory leak with a URL as its
trigger.

## Five kinds of storage

Easy to conflate, and the distinction decides where a database should live.

| Storage | Size | Survives | For |
|---|---|---|---|
| **RAM** (`gc`) | 7.9 MB | nothing | working data |
| **RTC memory** | 8 KB | soft reset, deep sleep — **not** power loss | crash breadcrumbs |
| **NVS** | 24 KB | everything | small durable key/value |
| **Filesystem** (`vfs`) | 14.7 MB | everything | files, logs, rows |
| **`factory`** | 2 MB | everything | the firmware; read-only to you |

Three of these are separate partitions in the same 16MB flash chip, which is
why the partition table is worth showing on the dashboard.

**NVS** (`esp32.NVS`) is a key/value store with wear-levelling, living in the
24KB `nvs` partition. Wear-levelling matters because raw flash dies after
~100k erase cycles, and a counter written every boot would otherwise punch
through one sector. It handles integers and blobs:

```python
nvs = esp32.NVS('stats')
nvs.set_i32('boots', 42)
nvs.commit()          # nothing is durable until this
```

It is deliberately small. Bulk data belongs on the filesystem.

**RTC memory** (`machine.RTC().memory()`) is 8KB of SRAM in the RTC power
domain. It survives a soft reset and deep sleep but *not* a power cut, which
makes it exactly right for a breadcrumb written on the way down and read on the
way back up — "what was I doing when I died?" — and wrong for anything that
must outlive a pulled cable.

### One volume, LittleFS2

`vfs.mount()` lists mounted volumes — the equivalent of drives. There is
normally exactly one, a **LittleFS2** filesystem at `/`. Log-structured and
power-fail safe, unlike FAT: pulling the plug mid-write does not corrupt it.

The dashboard shows it as a usage bar plus a full file tree with per-file size
bars. Listings use `ilistdir()`, which returns name, mode and size in one call
rather than `listdir()` followed by a `stat()` per entry.

Worth noting: 122,880 B used for 95,924 B of files. The ~27KB gap is LittleFS
block overhead — expected, but surprising if you assume file bytes equal disk
bytes.

For the database pivot the split is: **NVS for metadata** (schema version, row
count, last-write timestamp), **filesystem for rows**.

## Where boot time goes

`ticks_ms()` counts from chip reset, so the first call in `main.py` is already
a measurement of everything before it. That number was previously discarded.
Recording it and three more marks gives the whole timeline:

```text
interpreter+imports     492 ms
wifi join              3573 ms     <- 84% of boot
ntp sync                189 ms
serving                   2 ms
TOTAL                  4256 ms
```

**WiFi join dominates**, at 84% of the time from reset to first page served.
Nothing else is worth optimising until that is, and it is largely out of the
board's hands — it is DHCP and association on a marginal link. Everything the
code actually controls adds up to under 700ms.

Phases are recorded as they complete, so a board that dies during WiFi join
still has its earlier phases readable from the REPL — which is exactly when
you want them.

## Benchmark, with guards

Makes "240MHz" concrete. It would have caught this board's original
misconfiguration instantly: it shipped at 160MHz with PSRAM off, which no
version string reveals but a benchmark shows in one run.

| Test | ESP32-S3 @ 240MHz | Desktop CPython | Ratio |
|---|---|---|---|
| integer | 272k ops/s | 9.8M ops/s | 36x |
| float | 151k ops/s | 15.4M ops/s | 102x |
| string | 20k ops/s | 15.2M ops/s | 765x |
| list | 165k ops/s | 12.0M ops/s | 73x |

The string result is the one worth staring at. Naive concatenation in a loop
allocates on every step, and that is where a small interpreter on a small heap
suffers most — three orders of magnitude, against 36x for integer arithmetic.
It is a concrete argument for keeping string-building off the board, which is
what the JSON-plus-browser split already does.

### Three guards, and why each exists

**Thermal.** Refuses to start above 70C, well under the chip's 85C rating, and
reports the die temperature either side of the run. The first draft ran 272ms
and raised the die 2C — more than a button anyone can press deserves — so the
iteration counts were cut 5x by measurement. It now runs **54ms with a 1C
rise**, and the throughput figures are unchanged, confirming the shorter run
measures the same thing.

**Rate limiting.** The endpoint is unauthenticated on a LAN, which makes it a
free CPU-burn primitive for anything that can reach port 80. One real run per
30 seconds; requests inside the window get the cached result, which is cheaper
*and* more useful than an error. Verified by hammering:

```text
10 rapid requests -> 0 real runs, 10 served from cache
die temperature   -> flat at 39-40C
```

**Blocking.** The board answers one request at a time, so a benchmark is a
deliberate stall for everything else. At 54ms a polling dashboard sees one
slightly slow frame rather than a gap.

## Signal against temperature

Both series are already in the browser, so the correlation view costs the board
nothing: the scatter is drawn from the same samples the sparklines use, with
Pearson's r computed in JavaScript and reported only once there are at least
ten points — a correlation over five is noise with a number attached.

The expected reading is a **vertical smear**: RSSI moving over several dB while
the die holds within a degree or two. That is the useful negative result. It
says signal drift is the environment — people moving, other radios, the
router's own power management — and not the board warming up. A genuine
correlation would be a reason to suspect the board; its absence rules that out.

## The clock

The ESP32 has **no battery-backed RTC**. It boots at `2000-01-01 00:00:00`
every single time, so every timestamp is fiction until NTP runs.

`clock.py` syncs once at boot, immediately after the link comes up, and exposes
a re-sync button. Crucially it reports `synced` alongside the time rather than
quietly handing out a confident wrong answer — an unsynced board says "not
synced", not "January 1st 2000".

Once synced the board can also report **when it booted**, in wall-clock terms.
Uptime is always available, but placing it on a calendar needs an absolute
reference.

Timezone handling is deliberately crude: MicroPython has no tzdata, so
`UTC_OFFSET_HOURS` in `config.py` is a fixed offset, applied arithmetically. It
will be an hour out across a DST boundary — the right trade on a device with no
way to know the rules.

!!! warning "`wifi_scan()` is not on the dashboard"

    `network.WLAN.scan()` drops the link while it runs. On this board, scanning
    while associated wedged the radio for over two minutes and took the web
    server down with it — the page that triggered the scan could not be
    reloaded to see the result.

    It stays in `sysinfo.py` because the data is genuinely useful (29 visible
    APs, and channel congestion explains a marginal RSSI better than RSSI
    does), but it belongs in a REPL session, not a button anyone might click
    twice.

!!! note "The REPL and the app compete"

    `mpremote exec` interrupts `main.py`. A board left at a REPL prompt pings
    but refuses port 80 — that combination means "alive, app not running". Reset
    it to restore service. This bit repeatedly during development, and the
    native USB port is the recovery route when the bridge port is held by a
    stuck process.

## What carried over unchanged

Most of it, which is the point of the layout:

- `app.py` / `compat.py` / `dev_server.py` — the split that lets the same file
  run on the board and on a PC
- `deploy.ps1` — `mpremote` is chip-agnostic; only the file list grew
- `watch.ps1` — `/health` is still plain text for exactly this reason

The S2's `watch.ps1` polls the S3 without modification:

```powershell
.\watch.ps1 -Target esp32s3.local
```

## Signal

This board reads around **-78 dBm (marginal)** where it currently sits. It
serves fine, but mDNS lookups drop under load — a dozen rapid requests to
`esp32s3.local` lost two, while the same dozen to `192.168.1.158` lost none.
The failure is in name resolution, not the server.

Moving the board is the real fix; see
[Signal and Placement](../micropython/signal_and_placement.md). A DHCP
reservation on the MAC above is the workaround.
