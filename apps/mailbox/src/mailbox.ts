import { DurableObject } from 'cloudflare:workers';
import type { Sender } from './auth';
import { BOARD_POLL_S, LIMITS, pollAfter, TIMES } from './limits';

/**
 * `queued`     waiting for the board
 * `collected`  the board has it and has not answered yet
 * `done`       the board did it
 * `refused`    the board said no
 * `expired`    the board never collected it in time, so it did not happen
 * `no_answer`  the board collected it and never answered: it may have happened
 */
export type Status = 'queued' | 'collected' | 'done' | 'refused' | 'expired' | 'no_answer';

// Row and wire types are `type` aliases: SqlStorage.exec needs an index signature.
// eslint-disable-next-line @typescript-eslint/consistent-type-definitions
type Row = {
  seq: number;
  person: string;
  id: string;
  body: string;
  status: 'queued' | 'collected' | 'done' | 'refused';
  result: string | null;
  created_at: number;
  collected_at: number | null;
  finished_at: number | null;
  expires_at: number;
};

export interface MessageView {
  id: string;
  status: Status;
  body: string;
  result: string | null;
  created_at: number;
  collected_at: number | null;
  finished_at: number | null;
  expires_at: number;
}

export interface Outbox {
  messages: MessageView[];
  /** When the board last synced, or null if it never has. */
  board_last_seen: number | null;
  /** Seconds until asking again is worthwhile; null when nothing is pending. */
  poll_after_s: number | null;
}

export type Refusal = 'revoked' | 'conflict' | 'not_found' | 'too_many_open' | 'too_fast' | 'full';
export type Reply = { ok: true; outbox: Outbox } | { ok: false; error: Refusal };

export interface SyncRequest {
  results: {
    person: string;
    id: string;
    status: 'done' | 'refused';
    result?: string | undefined;
  }[];
  revoke: { person: string; min_generation: number }[];
  after: number;
  limit: number;
}

export interface Delivery {
  seq: number;
  person: string;
  id: string;
  body: string;
  created_at: number;
  expires_at: number;
}

export interface SyncReply {
  messages: Delivery[];
  /** More messages are waiting: sync again without the usual pause. */
  more: boolean;
  poll_after_s: number;
}

const OPEN = `status IN ('queued', 'collected')`;

function view(row: Row, now: number): MessageView {
  let status: Status = row.status;
  if (row.expires_at <= now) {
    if (status === 'queued') status = 'expired';
    if (status === 'collected') status = 'no_answer';
  }
  return {
    id: row.id,
    status,
    body: row.body,
    result: row.result,
    created_at: row.created_at,
    collected_at: row.collected_at,
    finished_at: row.finished_at,
    expires_at: row.expires_at,
  };
}

/** One app's mailbox. It stores and forwards; it never interprets a message. */
export class Mailbox extends DurableObject<Env> {
  private readonly sql: SqlStorage;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS messages (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        person TEXT NOT NULL,
        id TEXT NOT NULL,
        body TEXT NOT NULL,
        status TEXT NOT NULL,
        result TEXT,
        created_at INTEGER NOT NULL,
        collected_at INTEGER,
        finished_at INTEGER,
        expires_at INTEGER NOT NULL,
        purge_at INTEGER NOT NULL,
        UNIQUE (person, id)
      );
      CREATE INDEX IF NOT EXISTS messages_open ON messages (seq) WHERE ${OPEN};
      CREATE INDEX IF NOT EXISTS messages_purge ON messages (purge_at);
      CREATE TABLE IF NOT EXISTS people (
        person TEXT PRIMARY KEY,
        min_generation INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS board (
        one INTEGER PRIMARY KEY CHECK (one = 1),
        last_seen INTEGER NOT NULL
      );
    `);
  }

  /** Stores a message. Sending the same id and body again changes nothing. */
  async send(sender: Sender, id: string, body: string): Promise<Reply> {
    const now = Date.now();
    if (this.revoked(sender)) return { ok: false, error: 'revoked' };

    const existing = this.find(sender.person, id);
    if (existing) {
      return existing.body === body
        ? this.reply([existing], now)
        : { ok: false, error: 'conflict' };
    }

    const mine = this.sql
      .exec<{ recent: number; open: number }>(
        `SELECT count(CASE WHEN created_at > ? THEN 1 END) AS recent,
                count(CASE WHEN ${OPEN} AND expires_at > ? THEN 1 END) AS open
         FROM messages WHERE person = ?`,
        now - TIMES.hour,
        now,
        sender.person,
      )
      .one();
    if (mine.open >= LIMITS.openPerPerson) return { ok: false, error: 'too_many_open' };
    if (mine.recent >= LIMITS.sendsPerHour) return { ok: false, error: 'too_fast' };
    const box = this.sql
      .exec<{ open: number }>(
        `SELECT count(*) AS open FROM messages WHERE ${OPEN} AND expires_at > ?`,
        now,
      )
      .one();
    if (box.open >= LIMITS.openPerBox) return { ok: false, error: 'full' };

    const expires = now + TIMES.expires;
    const row = this.sql
      .exec<Row>(
        `INSERT INTO messages (person, id, body, status, created_at, expires_at, purge_at)
         VALUES (?, ?, ?, 'queued', ?, ?, ?) RETURNING *`,
        sender.person,
        id,
        body,
        now,
        expires,
        expires + TIMES.keep,
      )
      .one();
    if ((await this.ctx.storage.getAlarm()) === null) {
      await this.ctx.storage.setAlarm(now + TIMES.sweep);
    }
    return this.reply([row], now);
  }

  get(sender: Sender, id: string): Reply {
    if (this.revoked(sender)) return { ok: false, error: 'revoked' };
    const row = this.find(sender.person, id);
    return row ? this.reply([row], Date.now()) : { ok: false, error: 'not_found' };
  }

  /** A person's newest messages, newest first. */
  list(sender: Sender): Reply {
    if (this.revoked(sender)) return { ok: false, error: 'revoked' };
    const rows = this.sql
      .exec<Row>(
        'SELECT * FROM messages WHERE person = ? ORDER BY seq DESC LIMIT ?',
        sender.person,
        LIMITS.listed,
      )
      .toArray();
    return this.reply(rows, Date.now());
  }

  /**
   * The board's one call: hand in answers, then collect what is unanswered.
   * A message is delivered on every sync until it is answered, so one that a
   * crash interrupted comes back. The board must ignore ids it already did.
   */
  sync(request: SyncRequest): SyncReply {
    const now = Date.now();
    return this.ctx.storage.transactionSync(() => {
      this.sql.exec(
        `INSERT INTO board (one, last_seen) VALUES (1, ?)
         ON CONFLICT (one) DO UPDATE SET last_seen = excluded.last_seen`,
        now,
      );
      for (const { person, min_generation } of request.revoke) {
        this.sql.exec(
          `INSERT INTO people (person, min_generation) VALUES (?, ?)
           ON CONFLICT (person) DO UPDATE
           SET min_generation = max(min_generation, excluded.min_generation)`,
          person,
          min_generation,
        );
      }
      // The first answer wins, so a repeated sync is harmless.
      for (const { person, id, status, result } of request.results) {
        this.sql.exec(
          `UPDATE messages SET status = ?, result = ?, finished_at = ?, purge_at = ?
           WHERE person = ? AND id = ? AND finished_at IS NULL`,
          status,
          result ?? null,
          now,
          now + TIMES.keep,
          person,
          id,
        );
      }
      const rows = this.sql
        .exec<Row>(
          `SELECT * FROM messages WHERE ${OPEN} AND expires_at > ? AND seq > ?
           ORDER BY seq LIMIT ?`,
          now,
          request.after,
          request.limit + 1,
        )
        .toArray();
      const batch = rows.slice(0, request.limit);
      for (const row of batch) {
        if (row.status !== 'queued') continue;
        this.sql.exec(
          `UPDATE messages SET status = 'collected', collected_at = ? WHERE seq = ?`,
          now,
          row.seq,
        );
      }
      return {
        messages: batch.map(({ seq, person, id, body, created_at, expires_at }) => ({
          seq,
          person,
          id,
          body,
          created_at,
          expires_at,
        })),
        more: rows.length > batch.length,
        poll_after_s: BOARD_POLL_S,
      };
    });
  }

  /** Deletes old messages, hourly for as long as there are any. */
  override async alarm(): Promise<void> {
    const now = Date.now();
    this.sql.exec('DELETE FROM messages WHERE purge_at <= ?', now);
    const left = this.sql.exec('SELECT 1 FROM messages LIMIT 1').toArray().length;
    if (left > 0) await this.ctx.storage.setAlarm(now + TIMES.sweep);
  }

  private find(person: string, id: string): Row | undefined {
    return this.sql
      .exec<Row>('SELECT * FROM messages WHERE person = ? AND id = ?', person, id)
      .toArray()[0];
  }

  private revoked({ person, generation }: Sender): boolean {
    const row = this.sql
      .exec<{ min_generation: number }>(
        'SELECT min_generation FROM people WHERE person = ?',
        person,
      )
      .toArray()[0];
    return row !== undefined && generation < row.min_generation;
  }

  private reply(rows: Row[], now: number): Reply {
    const messages = rows.map((row) => view(row, now));
    const pending = messages.filter((m) => m.status === 'queued' || m.status === 'collected');
    const newest = Math.max(...pending.map((m) => m.created_at));
    const board = this.sql.exec<{ last_seen: number }>('SELECT last_seen FROM board').toArray()[0];
    return {
      ok: true,
      outbox: {
        messages,
        board_last_seen: board?.last_seen ?? null,
        poll_after_s: pending.length > 0 ? pollAfter(now - newest) : null,
      },
    };
  }
}
