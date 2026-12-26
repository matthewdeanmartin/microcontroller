const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export const LIMITS = {
  /** One command from a person, in UTF-8 bytes. */
  bodyBytes: 1024,
  /** One answer from the board, in UTF-8 bytes. */
  resultBytes: 2048,
  /** Unanswered messages in one box. */
  openPerBox: 1000,
  /** Unanswered messages from one person. */
  openPerPerson: 20,
  sendsPerHour: 20,
  /** Messages in a person's list. */
  listed: 50,
  /** Answers, revocations and collected messages in one sync. */
  batch: 50,
  sendRequestBytes: 8 * 1024,
  syncRequestBytes: 256 * 1024,
} as const;

export const TIMES = {
  hour: HOUR,
  /** The board has this long to collect and answer a message. */
  expires: 7 * DAY,
  /** An answered or expired message stays readable this long. */
  keep: 7 * DAY,
  sweep: HOUR,
} as const;

/** How long the board should wait before its next sync, in seconds. */
export const BOARD_POLL_S = 10;

/**
 * How long a page should wait before asking again, given the age of its newest
 * unanswered message. Browsers checking too often are the main running cost.
 */
export function pollAfter(ageMs: number): number {
  if (ageMs < 30_000) return 5;
  if (ageMs < 5 * MINUTE) return 15;
  if (ageMs < HOUR) return 60;
  return 300;
}
