# Deploy the mailbox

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
