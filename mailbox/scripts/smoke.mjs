// Plays both a person and a board against a running mailbox.
//   BOX_KEYS='{"smoke":"..."}' node scripts/smoke.mjs http://127.0.0.1:8788
import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { boardToken, keyFor, senderToken } from './keys.mjs';

const url = process.argv[2] ?? 'http://127.0.0.1:8788';
const box = 'smoke'; // A box of its own, so a real board's messages are never touched.
const key = keyFor(box);
const person = `smoke-${randomUUID().slice(0, 8)}`;

async function call(path, token, body) {
  const response = await fetch(`${url}/v1/${box}/${path}`, {
    method: body ? 'POST' : 'GET',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    ...(body && { body: JSON.stringify(body) }),
  });
  return { status: response.status, json: await response.json() };
}

const sender = senderToken(key, box, person);
const board = boardToken(key, box);
const id = randomUUID();

assert.equal((await call('messages', `${sender.slice(0, -2)}xx`)).status, 401);
const sent = await call('messages', sender, { id, body: 'rsvp E12 going +1' });
assert.equal(sent.status, 202);
assert.equal(sent.json.messages[0].status, 'queued');

const collected = await call('sync', board, { limit: 50 });
assert.equal(collected.status, 200);
assert.ok(collected.json.messages.some((m) => m.id === id));
assert.equal((await call(`messages/${id}`, sender)).json.messages[0].status, 'collected');

await call('sync', board, { results: [{ person, id, status: 'done', result: 'See you there' }] });
const done = (await call('messages', sender)).json.messages[0];
assert.deepEqual([done.status, done.result], ['done', 'See you there']);
console.log(`smoke: queued -> collected -> done at ${url}`);
