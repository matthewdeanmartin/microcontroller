import { z } from 'zod';

export const NAME = /^[A-Za-z0-9_-]{1,32}$/;
const SENDER_TOKEN = /^([A-Za-z0-9_-]{1,32})\.(0|[1-9]\d{0,8})\.([A-Za-z0-9_-]{43})$/;
const MAC = /^[A-Za-z0-9_-]{43}$/;

const boxKeys = z.record(z.string().regex(NAME), z.string().regex(/^[0-9a-f]{64}$/));

export interface Sender {
  person: string;
  /** Raised by the board to cancel a person's older tokens. */
  generation: number;
}

/** The box's key, or null for a box that does not exist. Throws if BOX_KEYS is malformed. */
function boxKey(keys: string, box: string): Uint8Array<ArrayBuffer> | null {
  const parsed = boxKeys.parse(JSON.parse(keys));
  const hex = Object.hasOwn(parsed, box) ? parsed[box] : undefined;
  if (hex === undefined) return null;
  return Uint8Array.from({ length: 32 }, (_, i) => parseInt(hex.slice(i * 2, i * 2 + 2), 16));
}

/** Checks an HMAC-SHA-256 in constant time. */
async function verify(key: Uint8Array<ArrayBuffer>, text: string, mac: string): Promise<boolean> {
  const imported = await crypto.subtle.importKey(
    'raw',
    key,
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['verify'],
  );
  const bytes = Uint8Array.from(atob(mac.replaceAll('-', '+').replaceAll('_', '/')), (c) =>
    c.charCodeAt(0),
  );
  return crypto.subtle.verify('HMAC', imported, bytes, new TextEncoder().encode(text));
}

function bearer(header: string | undefined): string | null {
  return header?.startsWith('Bearer ') ? header.slice(7) : null;
}

/** Who a sender token belongs to. Needs no storage, so junk stops here. */
export async function authenticateSender(
  keys: string,
  box: string,
  header: string | undefined,
): Promise<Sender | null> {
  const key = boxKey(keys, box);
  const match = SENDER_TOKEN.exec(bearer(header) ?? '');
  if (!key || !match) return null;
  const [, person = '', generation = '', mac = ''] = match;
  const text = `mailbox.v1.send\n${box}\n${person}\n${generation}`;
  return (await verify(key, text, mac)) ? { person, generation: Number(generation) } : null;
}

export async function authenticateBoard(
  keys: string,
  box: string,
  header: string | undefined,
): Promise<boolean> {
  const key = boxKey(keys, box);
  const mac = bearer(header) ?? '';
  if (!key || !MAC.test(mac)) return false;
  return verify(key, `mailbox.v1.board\n${box}`, mac);
}
