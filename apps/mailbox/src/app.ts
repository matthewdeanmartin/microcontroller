import { Hono, type Context } from 'hono';
import { bodyLimit } from 'hono/body-limit';
import { cors } from 'hono/cors';
import { createMiddleware } from 'hono/factory';
import { z } from 'zod';
import { authenticateBoard, authenticateSender, NAME, type Sender } from './auth';
import { LIMITS } from './limits';
import type { Refusal, Reply } from './mailbox';

interface SenderEnv {
  Bindings: Env;
  Variables: { sender: Sender };
}

const utf8 = new TextEncoder();
const text = (bytes: number) =>
  z.string().refine((s) => utf8.encode(s).length <= bytes, `at most ${bytes} bytes of UTF-8`);
const person = z.string().regex(NAME);
/** Chosen at random by the sender, so that a retry is recognised. */
const messageId = z.string().regex(/^[A-Za-z0-9_-]{16,64}$/);

const sendSchema = z.strictObject({ id: messageId, body: text(LIMITS.bodyBytes).min(1) });
const syncSchema = z.strictObject({
  results: z
    .array(
      z.strictObject({
        person,
        id: messageId,
        status: z.enum(['done', 'refused']),
        result: text(LIMITS.resultBytes).optional(),
      }),
    )
    .max(LIMITS.batch)
    .default([]),
  revoke: z
    .array(z.strictObject({ person, min_generation: z.int().min(0).max(999_999_999) }))
    .max(LIMITS.batch)
    .default([]),
  after: z.int().min(0).default(0),
  limit: z.int().min(0).max(LIMITS.batch).default(10),
});

const REFUSALS: Record<Refusal, { status: 401 | 404 | 409 | 429 | 503; retryAfter?: number }> = {
  revoked: { status: 401 },
  not_found: { status: 404 },
  conflict: { status: 409 },
  too_many_open: { status: 429, retryAfter: 60 },
  too_fast: { status: 429, retryAfter: 600 },
  full: { status: 503, retryAfter: 300 },
};

function answer(c: Context, reply: Reply, status: 200 | 202 = 200): Response {
  if (reply.ok) return c.json(reply.outbox, status);
  const refusal = REFUSALS[reply.error];
  if (refusal.retryAfter) c.header('Retry-After', String(refusal.retryAfter));
  return c.json({ error: reply.error }, refusal.status);
}

async function readJson<T>(c: Context, schema: z.ZodType<T>): Promise<T | Response> {
  const parsed = schema.safeParse(await c.req.json<unknown>().catch(() => undefined));
  if (parsed.success) return parsed.data;
  const issue = parsed.error.issues[0];
  return c.json(
    { error: 'invalid', field: issue?.path.join('.') ?? '', message: issue?.message ?? '' },
    400,
  );
}

const limitBody = (maxSize: number) =>
  bodyLimit({ maxSize, onError: (c) => c.json({ error: 'too_large' }, 413) });

async function tooFast(c: Context<SenderEnv>, caller: string): Promise<Response | null> {
  const { success } = await c.env.CALLER_LIMIT.limit({ key: caller });
  if (success) return null;
  c.header('Retry-After', '60');
  return c.json({ error: 'rate_limited' }, 429);
}

/** An unknown box and a bad token look the same, so box names cannot be probed. */
const senderOnly = createMiddleware<SenderEnv>(async (c, next) => {
  const box = c.req.param('box') ?? '';
  const sender = await authenticateSender(c.env.BOX_KEYS, box, c.req.header('Authorization'));
  if (!sender) return c.json({ error: 'unauthorized' }, 401);
  const slow = await tooFast(c, `${box}/person/${sender.person}`);
  if (slow) return slow;
  c.set('sender', sender);
  await next();
  return undefined;
});

const boardOnly = createMiddleware<SenderEnv>(async (c, next) => {
  const box = c.req.param('box') ?? '';
  if (!(await authenticateBoard(c.env.BOX_KEYS, box, c.req.header('Authorization')))) {
    return c.json({ error: 'unauthorized' }, 401);
  }
  const slow = await tooFast(c, `${box}/board`);
  if (slow) return slow;
  await next();
  return undefined;
});

export const app = new Hono<SenderEnv>();

app.use(async (c, next) => {
  await next();
  c.header('Cache-Control', 'no-store');
});

app.get('/health', (c) => c.json({ ok: true }));

// Only the pages people send from. The board is not a browser.
app.use(
  '/v1/:box/messages/*',
  cors({
    origin: (origin, c: Context<{ Bindings: Env }>) =>
      c.env.ALLOWED_ORIGINS.split(',').some((allowed) => allowed.trim() === origin) ? origin : null,
    allowMethods: ['GET', 'POST'],
    allowHeaders: ['Authorization', 'Content-Type'],
    exposeHeaders: ['Retry-After'],
    maxAge: 7200,
  }),
);

app.post('/v1/:box/messages', senderOnly, limitBody(LIMITS.sendRequestBytes), async (c) => {
  const message = await readJson(c, sendSchema);
  if (message instanceof Response) return message;
  const box = c.env.MAILBOX.getByName(c.req.param('box'));
  return answer(c, await box.send(c.get('sender'), message.id, message.body), 202);
});

app.get('/v1/:box/messages', senderOnly, async (c) =>
  answer(c, await c.env.MAILBOX.getByName(c.req.param('box')).list(c.get('sender'))),
);

app.get('/v1/:box/messages/:id', senderOnly, async (c) => {
  const box = c.env.MAILBOX.getByName(c.req.param('box'));
  return answer(c, await box.get(c.get('sender'), c.req.param('id')));
});

app.post('/v1/:box/sync', boardOnly, limitBody(LIMITS.syncRequestBytes), async (c) => {
  const request = await readJson(c, syncSchema);
  if (request instanceof Response) return request;
  return c.json(await c.env.MAILBOX.getByName(c.req.param('box')).sync(request));
});

app.notFound((c) => c.json({ error: 'not_found' }, 404));
app.onError((error, c) => {
  // The name only: a message could quote a key or a person's text.
  // eslint-disable-next-line no-console
  console.error(JSON.stringify({ event: 'unhandled_error', name: error.name }));
  return c.json({ error: 'internal' }, 500);
});
