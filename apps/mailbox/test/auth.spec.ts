import { describe, expect, it } from 'vitest';
import { authenticateBoard, authenticateSender } from '../src/auth';
import { KEYS } from './helpers';

const keys = JSON.stringify(KEYS);

// Made by scripts/keys.mjs with node:crypto. A board's implementation must
// produce these same strings.
const BOARD = 'TEj3fIoUE-s4DmLBCaFzupHExt0MQca189KPr-ccaBQ';
const SENDER = '12.3.3ln89KPGyYojfBXZMwddIouBEafGgn104mZzP4HOEz0';

describe('tokens', () => {
  it('match the published vectors', async () => {
    expect(await authenticateBoard(keys, 'party', `Bearer ${BOARD}`)).toBe(true);
    expect(await authenticateSender(keys, 'party', `Bearer ${SENDER}`)).toEqual({
      person: '12',
      generation: 3,
    });
  });

  it('work for one box and one role only', async () => {
    expect(await authenticateBoard(keys, 'nanacoin', `Bearer ${BOARD}`)).toBe(false);
    expect(await authenticateSender(keys, 'nanacoin', `Bearer ${SENDER}`)).toBeNull();
    expect(await authenticateBoard(keys, 'party', `Bearer ${SENDER.split('.')[2]!}`)).toBe(false);
    expect(await authenticateSender(keys, 'party', `Bearer 12.3.${BOARD}`)).toBeNull();
  });

  it.each([
    ['another person', SENDER.replace('12.', '13.')],
    ['another generation', SENDER.replace('.3.', '.4.')],
    ['a padded generation', SENDER.replace('.3.', '.03.')],
    ['a short signature', SENDER.slice(0, -1)],
    ['nothing', ''],
  ])('reject %s', async (_, token) => {
    expect(await authenticateSender(keys, 'party', `Bearer ${token}`)).toBeNull();
  });

  it('reject a missing header, another scheme and unknown boxes', async () => {
    expect(await authenticateSender(keys, 'party', undefined)).toBeNull();
    expect(await authenticateSender(keys, 'party', `Basic ${SENDER}`)).toBeNull();
    expect(await authenticateBoard(keys, 'party', undefined)).toBe(false);
    for (const box of ['chess', 'constructor', '__proto__', '']) {
      expect(await authenticateBoard(keys, box, `Bearer ${BOARD}`)).toBe(false);
    }
  });

  it('refuse to run on a malformed key', async () => {
    await expect(
      authenticateBoard('{"party":"short"}', 'party', `Bearer ${BOARD}`),
    ).rejects.toThrow();
  });
});
