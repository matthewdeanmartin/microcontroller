# Async worker

Shows how a tiny web server can do slow work without making anyone wait. The page asks for a job, gets a token at once,
and checks back until the result is ready. Written in Rust for the
[ESP32-S2 Mini](../../boards/BOARD_SKILL_ESP32_S2_MINI.md).

The job here is asking a public time server for the time.

## Install

On a PC, with Rust and `make`:

```sh
cd demos/async_worker_rs
make run            # http://127.0.0.1:8080
```

For a board you need the [firmware tools](../../miniframework/docs/INSTALL.md#put-it-on-a-board). Copy `config_example.py` to
`config.py`, add your Wi-Fi, and run:

```sh
make firmware
bash scripts/deploy.sh COMn --provision     # first time: backs up the board, then replaces it
make deploy PORT=COMn                       # later updates
```

The backup can take an hour or two on an S2. `--skip-backup` avoids it.

## Use

| Request | Answer |
|---|---|
| `POST /api/jobs` | 202 with a token |
| `GET /api/jobs/{token}` | `queued`, `running`, `succeeded` or `failed` |

A full queue answers 503 and never drops an accepted job. [Details, settings and sizes](docs/details.md)

## Prior art

- **[HTTP 202](https://www.rfc-editor.org/rfc/rfc9110.html#name-202-accepted)** and the
  **[asynchronous request-reply pattern](https://learn.microsoft.com/en-us/azure/architecture/patterns/asynchronous-request-reply)**
  are the standard form of this idea.
- **[miniframework](../../miniframework/docs/RESOURCE_PROTECTION.md)** has a job queue ready to use.

## Limits

- Eight jobs at most, kept for two minutes. A restart loses them.
- Plain HTTP with no sign-in, and unauthenticated time.
- Sending the same request twice makes two jobs.
