# mailbox

Lets people on the internet use a board that is never on the internet.

A page leaves a message in the mailbox. The board, which only makes outbound
connections, collects it when it is ready and leaves an answer. A crowd makes
the queue longer; it cannot overload the board.

```text
page ── POST messages ──► mailbox ◄── POST sync ── board
     ◄─ GET messages ────         ── messages ──►
```

It is one Cloudflare Worker (Hono) with one SQLite-backed Durable Object per
app, called a **box** (`party`, `nanacoin`). It stores and forwards. It never
interprets a message and holds no app data.

## What a page can show

| Status | Meaning |
|---|---|
| `queued` | Waiting for the board |
| `collected` | The board has it and has not answered yet |
| `done` / `refused` | The board's answer, with an optional `result` |
| `expired` | Not collected within 7 days, so it did not happen |
| `no_answer` | Collected but never answered. **It may have happened** |

Every reply also has `board_last_seen` and `poll_after_s`: how long to wait
before asking again (5 s rising to 5 min, `null` when nothing is pending).
Please respect it. Impatient pages are the main running cost.

## API

Times are Unix milliseconds. Errors are `{"error":"..."}`; 429 and 503 carry
`Retry-After`.

| Call | Who | What |
|---|---|---|
| `POST /v1/{box}/messages` `{id, body}` | person | Send. 202. Repeating the same `id` and `body` is safe; the same `id` with another `body` is 409 |
| `GET /v1/{box}/messages` | person | Their newest 50 messages |
| `GET /v1/{box}/messages/{id}` | person | One message |
| `POST /v1/{box}/sync` | board | Hand in answers, collect messages |
| `GET /health` | anyone | `{"ok":true}` |

`id` is 16–64 random characters from `A-Za-z0-9_-`. A UUID is fine.

The board makes one kind of call, so it needs one TLS connection per poll:

```json
{
  "results": [{"person": "12", "id": "…", "status": "done", "result": "…"}],
  "revoke": [{"person": "12", "min_generation": 4}],
  "after": 0,
  "limit": 10
}
```

All fields are optional. The reply is `{messages: [{seq, person, id, body,
created_at, expires_at}], more, poll_after_s}`.

### Rules for the board

1. **Messages arrive at least once.** Each comes back on every sync until it is
   answered. Save the change, the `(person, id)` and the answer together, then
   answer. If the `(person, id)` is already saved, send the saved answer again.
2. Leave `after` at 0. Use it only to fetch the next batch before the previous
   one is answered.
3. **Do not trust the mailbox about who sent a message.** See below.

## Security

Each box has a 32-byte key, held by the board and by Cloudflare. Tokens are
HMAC-SHA-256 of these strings, in unpadded base64url:

| Token | Signed text | Bearer value |
|---|---|---|
| Board | `mailbox.v1.board\n{box}` | `{mac}` |
| Person | `mailbox.v1.send\n{box}\n{person}\n{generation}` | `{person}.{generation}.{mac}` |

The board makes people's tokens itself, with no call to Cloudflare.
`test/auth.spec.ts` has test vectors; `scripts/keys.mjs` is a second
implementation. To cancel a person's tokens, issue the next generation and send
`revoke`.

- **A token only lets someone leave a message.** Anyone with the box key, which
  includes Cloudflare, could forge one. So the `body` must carry the app's own
  signature, made with a key the mailbox never sees, covering the message `id`,
  a timestamp and the command. The board checks it before acting, and refuses
  timestamps older than it remembers ids for.
- **Bodies and results are readable at Cloudflare** unless the app encrypts them.
- Never send a PIN through here.

Limits: body 1 KB, result 2 KB, 1,000 unanswered per box, 20 per person, 20
sends per person per hour, about 60 calls per minute per caller. Answered and
expired messages are deleted after 7 days. See `src/limits.ts`.

## Work on it

Node 26 and Git Bash.

```sh
make install
make check     # format, types, lint, tests with coverage, dry-run deploy (CI runs this)
make dev       # http://127.0.0.1:8788, throwaway keys in .dev.vars
make smoke     # in another shell: plays a person and a board
```

After editing `wrangler.toml`, run `make types`. A site missing from
`ALLOWED_ORIGINS` looks like "server unreachable" in the browser while curl
works.

## Deploy

```sh
make cf-login
make keys BOXES='party nanacoin smoke'   # prints BOX_KEYS; keep it somewhere safe
make deploy
make secret                              # paste the BOX_KEYS line
BOX_KEYS='…' make smoke URL=https://mailbox.<account>.workers.dev
```

Changing a box's key cancels every token for that box, including the board's.

**On Workers Paid, usage has no ceiling by default.** Set a spending limit for
[Workers](https://developers.cloudflare.com/workers/platform/spend-management/)
and a separate one for
[Durable Objects](https://developers.cloudflare.com/durable-objects/platform/spend-management/).
Both apply to the whole account, so reaching one also stops your other Workers.
They act with a delay and are not an exact maximum. Junk without a valid token
is refused before it reaches a Durable Object, but still counts as a Worker
request.
