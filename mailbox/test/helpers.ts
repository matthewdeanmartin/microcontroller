import { exports } from 'cloudflare:workers';
import type { Outbox, SyncReply } from '../src/mailbox';

export const KEYS = { party: '07'.repeat(32), nanacoin: '08'.repeat(32) };
export type Box = keyof typeof KEYS;

async function mac(hex: string, text: string): Promise<string> {
  const raw = Uint8Array.from(hex.match(/../g)!, (h) => parseInt(h, 16));
  const algorithm = { name: 'HMAC', hash: 'SHA-256' };
  const key = await crypto.subtle.importKey('raw', raw, algorithm, false, ['sign']);
  const bytes = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(text));
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replaceAll('=', '');
}

export const boardToken = (box: Box) => mac(KEYS[box], `mailbox.v1.board\n${box}`);
export const senderToken = async (box: Box, person: string, generation = 0) =>
  `${person}.${generation}.${await mac(KEYS[box], `mailbox.v1.send\n${box}\n${person}\n${generation}`)}`;

export function request(
  path: string,
  token?: string,
  body?: unknown,
  headers: Record<string, string> = {},
): Promise<Response> {
  return exports.default.fetch(`https://mailbox.example${path}`, {
    method: body === undefined ? 'GET' : 'POST',
    headers: { ...(token && { Authorization: `Bearer ${token}` }), ...headers },
    ...(body !== undefined && { body: typeof body === 'string' ? body : JSON.stringify(body) }),
  });
}

export const newId = () => crypto.randomUUID();
/** A person nobody else in the suite uses: rate limits and storage are shared. */
export const newPerson = () => `p-${crypto.randomUUID().slice(0, 12)}`;

export async function outbox(response: Response): Promise<Outbox> {
  if (!response.ok) throw new Error(`${response.status}: ${await response.text()}`);
  return response.json();
}

export async function sync(box: Box, body: unknown = {}): Promise<SyncReply> {
  const response = await request(`/v1/${box}/sync`, await boardToken(box), body);
  if (!response.ok) throw new Error(`${response.status}: ${await response.text()}`);
  return response.json();
}
