# Mailbox API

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
