# HouseMetrics on Shoji

## Identifying the S2 Minis

Both boards reported a power-on boot. HouseMetrics started about three seconds before Ops. Windows had no ESP serial port for either. The observations below came from TLS-verified system reports, the project registries and the LAN neighbor table on December 19, 2026.

| Board | Wi-Fi MAC | Observed address | Healthy LED after the long pause |
|---|---|---|---|
| [HouseMetrics](https://housemetrics.local) | `80:65:99:f0:1c:9c` | 192.168.1.157 | H starts with four short flashes |
| [Ops web frontend](https://ops.local) | `80:65:99:f0:7b:68` | 192.168.1.159 | O starts with three long flashes |

Wait for three evenly spaced slow blinks, then a long pause. Read the first letter of the next group. A dot lasts about 0.2 s and a dash about 0.6 s. Both status LEDs use GPIO 15. The [status code](../../miniframework/crates/miniframework/src/status.rs) describes other patterns during startup or faults. Compare the [HouseMetrics](../../miniframework/apps/housemetrics/boards.py) and [Ops](../../miniframework/apps/ops_web/boards.py) registries. [Print two replacement labels](s2-labels.html).

## Launch

In Git Bash, from the monorepo root, run

```bash
cd thumbos
make metrics
```

The collector URL defaults to `https://housemetrics.local`. If multicast DNS is slow, `SHOJI_HM_IP=192.168.1.157 make metrics` uses the observed IP for the connection and still checks the hostname and certificate. Use `SHOJI_CA` for a trusted household PEM on another laptop. `SHOJI_METRICS` can specify another HTTPS collector or an HTTP simulator at a numeric loopback origin.

**Ctrl+M** opens the monitor from a newly built File Manager or Documents. **make house** starts all three windows. Use Board for the source, click a counter or use the arrow keys, and select five minutes through 24 hours of history. The graph shows UTC and the most recent value. Hover for readings at different times. Raw points use green. When the server returns buckets, the line shows means and the vertical bars show ranges. F5 refreshes. F6 toggles automatic updates. Browser opens the Angular site.

![Live S2 chip temperature in the graphical monitor](metrics-311.png)

**Ctrl+1 through Ctrl+7** use the same style choices as Classic. The monitor shares a graphical layout and a cell layout across the styles. In text mode F2 cycles boards, F3 cycles ranges, F7 changes grid, F8 advances the style and F9 opens the browser. The bottom key labels are clickable.

![80 by 25 readout from the same collector](metrics-turbo.png)

## First live dashboard

The Rust display reads the existing [series catalog and query API](../../miniframework/apps/housemetrics/API.md) over HTTPS. This is a client-side adapter. The S2 has no new firmware or Shoji endpoint, and no administrator credentials or device tokens are involved. Angular retains configuration, comparisons and diagnostics.

The monitor requests one chart with a target of 180 values and refreshes every 15 seconds while visible. It keeps only one request active, reuses the catalog on selection changes and discards responses to superseded selections. It checks the returned series key to guard against IDs being reassigned after restart. It keeps previous readings when offline and flags timestamps more than 90 seconds from the PC clock. That threshold is a display heuristic. Slower sensors can legitimately go longer between samples. Automatic reads stop when minimized or paused. Explicit selection changes still fetch history.
