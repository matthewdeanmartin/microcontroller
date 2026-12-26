import { runDurableObjectAlarm, runInDurableObject } from 'cloudflare:test';
import { env } from 'cloudflare:workers';
import { describe, expect, it } from 'vitest';
import { LIMITS, pollAfter, TIMES } from '../src/limits';
import type { Mailbox, SyncRequest } from '../src/mailbox';
import { newId, newPerson } from './helpers';

/** A box of its own per test. */
const box = () => env.MAILBOX.getByName(newId());
type Stub = ReturnType<typeof box>;

const quiet: SyncRequest = { results: [], revoke: [], after: 0, limit: 10 };
const sender = (generation = 0) => ({ person: newPerson(), generation });

/** Pretends `ms` have passed for everything stored. */
const age = (stub: Stub, ms: number) =>
  runInDurableObject(stub, (_: Mailbox, state) => {
    state.storage.sql.exec(
      `UPDATE messages SET created_at = created_at - ?1, expires_at = expires_at - ?1,
                           purge_at = purge_at - ?1`,
      ms,
    );
  });

const fill = (stub: Stub, person: string | null, rows: number, status = 'queued') =>
  runInDurableObject(stub, (_: Mailbox, state) => {
    const now = Date.now();
    for (let i = 0; i < rows; i++) {
      state.storage.sql.exec(
        `INSERT INTO messages (person, id, body, status, created_at, expires_at, purge_at)
         VALUES (?, ?, 'x', ?, ?, ?, ?)`,
        person ?? `filler-${i}`,
        newId(),
        status,
        now,
        now + TIMES.expires,
        now + TIMES.expires + TIMES.keep,
      );
    }
  });

describe('delivery', () => {
  it('redelivers until the board answers, then stops', async () => {
    const stub = box();
    const id = newId();
    await stub.send(sender(), id, 'hello');
    const first = await stub.sync(quiet);
    const again = await stub.sync(quiet);
    expect(again.messages).toEqual(first.messages);

    const { person } = first.messages[0]!;
    const after = await stub.sync({ ...quiet, results: [{ person, id, status: 'done' }] });
    expect(after.messages).toEqual([]);
  });

  it('delivers oldest first, in batches', async () => {
    const stub = box();
    const from = sender();
    for (const body of ['a', 'b', 'c']) await stub.send(from, newId(), body);
    const first = await stub.sync({ ...quiet, limit: 2 });
    expect(first.messages.map((m) => m.body)).toEqual(['a', 'b']);
    expect(first.more).toBe(true);
    const rest = await stub.sync({ ...quiet, limit: 2, after: first.messages[1]!.seq });
    expect(rest.messages.map((m) => m.body)).toEqual(['c']);
    expect(rest.more).toBe(false);
  });

  it('keeps the first answer', async () => {
    const stub = box();
    const from = sender();
    const id = newId();
    await stub.send(from, id, 'pay 5');
    const answer = (status: 'done' | 'refused', result: string) =>
      stub.sync({ ...quiet, results: [{ person: from.person, id, status, result }] });
    await answer('done', 'paid');
    await answer('refused', 'too late');
    expect(await stub.get(from, id)).toMatchObject({
      outbox: { messages: [{ status: 'done', result: 'paid' }], poll_after_s: null },
    });
  });

  it('ignores answers to messages it does not hold', async () => {
    const reply = await box().sync({
      ...quiet,
      results: [{ person: 'ghost', id: newId(), status: 'done' }],
    });
    expect(reply.messages).toEqual([]);
  });
});

describe('time', () => {
  it('expires what the board never collected, and does not deliver it late', async () => {
    const stub = box();
    const from = sender();
    const id = newId();
    await stub.send(from, id, 'dinner?');
    await age(stub, TIMES.expires + 1);
    expect((await stub.sync(quiet)).messages).toEqual([]);
    expect(await stub.get(from, id)).toMatchObject({
      outbox: { messages: [{ status: 'expired' }] },
    });
  });

  it('says "no answer" when the board collected it, and still takes a late one', async () => {
    const stub = box();
    const from = sender();
    const id = newId();
    await stub.send(from, id, 'dinner?');
    await stub.sync(quiet);
    await age(stub, TIMES.expires + 1);
    expect(await stub.get(from, id)).toMatchObject({
      outbox: { messages: [{ status: 'no_answer' }] },
    });
    await stub.sync({ ...quiet, results: [{ person: from.person, id, status: 'done' }] });
    expect(await stub.get(from, id)).toMatchObject({ outbox: { messages: [{ status: 'done' }] } });
  });

  it('sweeps old messages and stops when empty', async () => {
    const stub = box();
    const from = sender();
    await stub.send(from, newId(), 'old');
    expect(await runDurableObjectAlarm(stub)).toBe(true);
    expect(await stub.list(from)).toMatchObject({ outbox: { messages: [{ body: 'old' }] } });

    await age(stub, TIMES.expires + TIMES.keep + 1);
    expect(await runDurableObjectAlarm(stub)).toBe(true);
    expect(await stub.list(from)).toMatchObject({ outbox: { messages: [] } });
    expect(await runDurableObjectAlarm(stub)).toBe(false);
  });

  it('asks pages to back off as a message ages', () => {
    expect([0, 60_000, 600_000, TIMES.hour].map(pollAfter)).toEqual([5, 15, 60, 300]);
  });
});

describe('limits', () => {
  it('caps one person without affecting others', async () => {
    const stub = box();
    const busy = sender();
    await fill(stub, busy.person, LIMITS.openPerPerson);
    expect(await stub.send(busy, newId(), 'one more')).toEqual({
      ok: false,
      error: 'too_many_open',
    });
    expect((await stub.send(sender(), newId(), 'hi')).ok).toBe(true);
  });

  it('caps sends per hour even when answered', async () => {
    const stub = box();
    const busy = sender();
    await fill(stub, busy.person, LIMITS.sendsPerHour, 'done');
    expect(await stub.send(busy, newId(), 'x')).toEqual({ ok: false, error: 'too_fast' });
    await age(stub, TIMES.hour);
    expect((await stub.send(busy, newId(), 'x')).ok).toBe(true);
  });

  it('caps the box, but still recognises a retry', async () => {
    const stub = box();
    const from = sender();
    const id = newId();
    await stub.send(from, id, 'in time');
    await fill(stub, null, LIMITS.openPerBox - 1);
    expect(await stub.send(sender(), newId(), 'x')).toEqual({ ok: false, error: 'full' });
    expect((await stub.send(from, id, 'in time')).ok).toBe(true);
  });
});

describe('revocation', () => {
  it('cancels older tokens for every call, and never goes backwards', async () => {
    const stub = box();
    const old = sender(1);
    const id = newId();
    await stub.send(old, id, 'x');
    await stub.sync({ ...quiet, revoke: [{ person: old.person, min_generation: 2 }] });
    await stub.sync({ ...quiet, revoke: [{ person: old.person, min_generation: 0 }] });
    const refused = { ok: false, error: 'revoked' };
    expect(await stub.send(old, newId(), 'y')).toEqual(refused);
    expect(await stub.get(old, id)).toEqual(refused);
    expect(await stub.list(old)).toEqual(refused);
    expect((await stub.get({ ...old, generation: 2 }, id)).ok).toBe(true);
  });
});
