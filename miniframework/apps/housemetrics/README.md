# housemetrics

A metrics store and dashboard for a house, on an ESP32-S2 Mini. Other boards push readings to it, or it collects them,
and your browser draws the graphs.

It is also the reference app for [miniframework](../../README.md), and the one to copy when you start your own.

## Install

On a PC, in `miniframework/`:

```sh
(cd web && npm ci)
make run-bundle        # http://127.0.0.1:8080, password "admin"
```

For a board, follow [Install an app](../../docs/INSTALL.md) and then [DEPLOY.md](DEPLOY.md). It needs an
[S2 Mini](../../../boards/BOARD_SKILL_ESP32_S2_MINI.md) or anything larger.

## Use

- **Dashboard** graphs any series over 15 minutes to 7 days, up to eight at once.
- **Devices** makes a token for each board that pushes readings, and lists the boards to collect from.
- **System** shows the collector's own health and log.
- **Format lab** compares JSON with four binary formats on your board.

Push a reading as an Influx line. It accepts any miniframework format too:

```sh
curl -H "Authorization: Bearer hm_..." -d 'temp,room=attic value=21.5' http://housemetrics.local/api/v1/write
```

[API](API.md) · [Choose what it collects](docs/scraping.md) · [What the format lab found](../../docs/FORMATS.md)

## Prior art

- **[Prometheus](https://prometheus.io/) with [Grafana](https://grafana.com/oss/grafana/)**, or
  **[InfluxDB](https://www.influxdata.com/)**, are what to run if you have a real server: durable, queryable and with
  alerts. housemetrics borrows Prometheus's scraping and InfluxDB's line format.
- **[Gorilla](https://www.vldb.org/pvldb/vol8/p1816-teller.pdf)**, Facebook's in-memory store, is where its compression
  comes from. Real sensor data takes about 2.7 bytes a point.

## Limits

- **Readings live in RAM.** A restart or power cut loses them. Tokens and collection targets survive.
- It holds 64 series, with detailed points for as long as they fit and 15-minute summaries for three days.
- Anyone on your network can read. Only writing needs a token.
- It doesn't send alerts.
