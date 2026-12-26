// Makes box keys and the tokens derived from them. Uses node:crypto, not the
// Worker's code, so the two implementations check each other.
import { createHmac, randomBytes } from 'node:crypto';
import { pathToFileURL } from 'node:url';

const mac = (key, text) =>
  createHmac('sha256', Buffer.from(key, 'hex')).update(text).digest('base64url');

export const newKey = () => randomBytes(32).toString('hex');
export const boardToken = (key, box) => mac(key, `mailbox.v1.board\n${box}`);
export const senderToken = (key, box, person, generation = 0) =>
  `${person}.${generation}.${mac(key, `mailbox.v1.send\n${box}\n${person}\n${generation}`)}`;

/** The box's key from BOX_KEYS in the environment. */
export function keyFor(box) {
  const key = JSON.parse(process.env.BOX_KEYS || '{}')[box];
  if (!key) throw new Error(`BOX_KEYS has no key for "${box}"`);
  return key;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [command, box, person, generation] = process.argv.slice(2);
  if (command === 'new' && box) {
    const names = process.argv.slice(3);
    console.log(JSON.stringify(Object.fromEntries([box, ...names].map((b) => [b, newKey()]))));
  } else if (command === 'board' && box) console.log(boardToken(keyFor(box), box));
  else if (command === 'sender' && box && person)
    console.log(senderToken(keyFor(box), box, person, generation ?? 0));
  else {
    console.error('usage: keys.mjs new BOX... | board BOX | sender BOX PERSON [GENERATION]');
    process.exit(2);
  }
}
