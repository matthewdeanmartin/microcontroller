import { createExecutionContext } from 'cloudflare:test';
import { env } from 'cloudflare:workers';
import { describe, expect, it, vi } from 'vitest';
import { app } from '../src/app';
import { boardToken, newId, newPerson, outbox, request, senderToken, sync } from './helpers';

const MESSAGES = '/v1/party/messages';

describe('a round trip', () => {
  it('goes queued, collected, done', async () => {
    const person = newPerson();
    const token = await senderToken('party', person);
    const id = newId();
    const sent = await request(MESSAGES, token, { id, body: 'rsvp E12 going +1' });
    expect(sent.status).toBe(202);
    expect(sent.headers.get('Cache-Control')).toBe('no-store');
    expect(await outbox(sent)).toMatchObject({
      messages: [{ id, status: 'queued', result: null }],
      poll_after_s: 5,
    });

    const { messages } = await sync('party', { limit: 50 });
    expect(messages.find((m) => m.id === id)).toMatchObject({ person, body: 'rsvp E12 going +1' });
    const waiting = await outbox(await request(`${MESSAGES}/${id}`, token));
    expect(waiting.messages[0]!.status).toBe('collected');
    expect(waiting.board_last_seen).toBeGreaterThan(Date.now() - 60_000);

    await sync('party', { results: [{ person, id, status: 'done', result: 'See you there' }] });
    expect(await outbox(await request(MESSAGES, token))).toMatchObject({
      messages: [{ id, status: 'done', result: 'See you there' }],
      poll_after_s: null,
    });
  });

  it('treats a repeated send as one message and a changed one as a conflict', async () => {
    const token = await senderToken('party', newPerson());
    const id = newId();
    const bodies = ['going', 'going', 'maybe'];
    const statuses: number[] = [];
    for (const body of bodies) {
      statuses.push((await request(MESSAGES, token, { id, body })).status);
    }
    expect(statuses).toEqual([202, 202, 409]);
    expect((await outbox(await request(MESSAGES, token))).messages).toHaveLength(1);
  });
});

describe('privacy', () => {
  it('shows people only their own messages, even with a guessed id', async () => {
    const [mine, theirs] = [
      await senderToken('party', newPerson()),
      await senderToken('party', newPerson()),
    ];
    const id = newId();
    await request(MESSAGES, mine, { id, body: 'secret' });
    expect((await request(`${MESSAGES}/${id}`, theirs)).status).toBe(404);
    expect((await outbox(await request(MESSAGES, theirs))).messages).toEqual([]);
  });

  it('keeps boxes apart', async () => {
    const id = newId();
    await request(MESSAGES, await senderToken('party', newPerson()), { id, body: 'x' });
    const { messages } = await sync('nanacoin', { limit: 50 });
    expect(messages.some((m) => m.id === id)).toBe(false);
  });

  it('answers 401 alike for bad tokens, wrong roles and unknown boxes', async () => {
    const person = await senderToken('party', newPerson());
    const attempts = [
      request(MESSAGES),
      request(MESSAGES, await boardToken('party')),
      request('/v1/party/sync', person, {}),
      request('/v1/chess/messages', person),
    ];
    for (const response of await Promise.all(attempts)) {
      expect(response.status).toBe(401);
      expect(await response.json()).toEqual({ error: 'unauthorized' });
    }
  });
});

describe('input', () => {
  it.each([
    ['not JSON', '{'],
    ['a short id', { id: 'abc', body: 'x' }],
    ['an empty body', { id: 'a'.repeat(16), body: '' }],
    ['too many bytes in few characters', { id: 'a'.repeat(16), body: '🎉'.repeat(257) }],
    ['an unknown field', { id: 'a'.repeat(16), body: 'x', person: 'nana' }],
  ])('refuses %s', async (_, body) => {
    const response = await request(MESSAGES, await senderToken('party', newPerson()), body);
    expect(response.status).toBe(400);
    expect(await response.json()).toMatchObject({ error: 'invalid' });
  });

  it('refuses oversized requests before parsing them', async () => {
    const token = await senderToken('party', newPerson());
    const response = await request(MESSAGES, token, { id: newId(), body: 'x'.repeat(9000) });
    expect(response.status).toBe(413);
  });

  it('refuses a malformed sync', async () => {
    const response = await request('/v1/party/sync', await boardToken('party'), { limit: 51 });
    expect(await response.json()).toMatchObject({ error: 'invalid', field: 'limit' });
  });

  it('says when to retry', async () => {
    const token = await senderToken('party', newPerson());
    let last = new Response();
    for (let i = 0; i <= 20; i++) last = await request(MESSAGES, token, { id: newId(), body: 'x' });
    expect(last.status).toBe(429);
    expect(last.headers.get('Retry-After')).toBe('60');
  });

  it('limits how often one caller may ask', async () => {
    const token = await senderToken('party', newPerson());
    const statuses = new Set<number>();
    for (let i = 0; i < 125; i++) statuses.add((await request(MESSAGES, token)).status);
    expect([...statuses]).toEqual([200, 429]);
  });
});

describe('browsers', () => {
  const preflight = (origin: string) =>
    app.request(
      MESSAGES,
      {
        method: 'OPTIONS',
        headers: { Origin: origin, 'Access-Control-Request-Method': 'POST' },
      },
      env,
      createExecutionContext(),
    );

  it('allows listed sites only', async () => {
    const good = await preflight('http://127.0.0.1:4200');
    expect(good.headers.get('Access-Control-Allow-Origin')).toBe('http://127.0.0.1:4200');
    expect(good.headers.get('Access-Control-Allow-Headers')).toContain('Authorization');
    const bad = await preflight('https://evil.example');
    expect(bad.headers.get('Access-Control-Allow-Origin')).toBeNull();
  });

  it('can read an error', async () => {
    const response = await request(MESSAGES, 'nope', undefined, {
      Origin: 'https://site.example',
    });
    expect(response.status).toBe(401);
    expect(response.headers.get('Access-Control-Allow-Origin')).toBe('https://site.example');
  });
});

describe('the rest', () => {
  it('has a health check and JSON 404s', async () => {
    expect(await (await request('/health')).json()).toEqual({ ok: true });
    const missing = await request('/nope');
    expect(missing.status).toBe(404);
    expect(await missing.json()).toEqual({ error: 'not_found' });
  });

  it('hides the cause when misconfigured', async () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const broken = { ...env, BOX_KEYS: '{"party":"secret-ish"}' };
    const response = await app.request(MESSAGES, {}, broken, createExecutionContext());
    expect(response.status).toBe(500);
    expect(await response.json()).toEqual({ error: 'internal' });
    expect(JSON.stringify(log.mock.calls)).not.toContain('secret-ish');
    log.mockRestore();
  });

  it('exports only the handler and the Durable Object', async () => {
    // workerd treats every named export of the entry module as an entrypoint.
    expect(Object.keys(await import('../src/index')).sort()).toEqual(['Mailbox', 'default']);
  });
});
