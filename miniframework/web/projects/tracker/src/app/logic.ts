// Pure helpers for the tracker UI: no Angular, so vitest tests them in Node.

export interface Filter {
  state: 'open' | 'closed' | 'all';
  labels: string[];
  q: string;
  priority: string;
  assignee: string;
}

export const EMPTY_FILTER: Filter = { state: 'open', labels: [], q: '', priority: '', assignee: '' };

/** The API query for a filter: only what is set. */
export function issuesQuery(f: Filter, limit = 100): string {
  const p = new URLSearchParams({ state: f.state, limit: String(limit) });
  if (f.labels.length) p.set('label', f.labels.join(','));
  if (f.q.trim()) p.set('q', f.q.trim());
  if (f.priority) p.set('priority', f.priority);
  if (f.assignee.trim()) p.set('assignee', f.assignee.trim());
  return `/api/v1/issues?${p}`;
}

/** The filter in the page's own URL, so a filtered list can be shared. */
export function filterFromParams(params: Record<string, string | undefined>): Filter {
  const state = params['state'];
  return {
    state: state === 'closed' || state === 'all' ? state : 'open',
    labels: parseLabels(params['label'] ?? ''),
    q: params['q'] ?? '',
    priority: params['priority'] ?? '',
    assignee: params['assignee'] ?? '',
  };
}

export function filterToParams(f: Filter): Record<string, string | null> {
  return {
    state: f.state === 'open' ? null : f.state,
    label: f.labels.length ? f.labels.join(',') : null,
    q: f.q.trim() || null,
    priority: f.priority || null,
    assignee: f.assignee.trim() || null,
  };
}

/** `sre, Board:gamematcher` -> `['board:gamematcher', 'sre']`, as the server stores them. */
export function parseLabels(text: string): string[] {
  const out = text
    .split(/[,\s]+/)
    .map((l) => l.trim().toLowerCase())
    .filter((l) => l.length > 0);
  return [...new Set(out)].sort();
}

/** Adds the label if absent, removes it if present. */
export function toggle(labels: string[], label: string): string[] {
  return labels.includes(label) ? labels.filter((l) => l !== label) : [...labels, label].sort();
}

/** "just now", "5 min ago", "3 h ago", "2 days ago", then the date. */
export function ago(ms: number, now = Date.now()): string {
  if (!ms) return '—';
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 60) return 'just now';
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 48) return `${h} h ago`;
  const d = Math.round(h / 24);
  if (d < 30) return `${d} days ago`;
  return new Date(ms).toISOString().slice(0, 10);
}

/** A label's look: `board:x` and `runbook:x` get their prefix dimmed. */
export function labelParts(label: string): { prefix: string; name: string } {
  const i = label.indexOf(':');
  return i > 0 ? { prefix: label.slice(0, i + 1), name: label.slice(i + 1) } : { prefix: '', name: label };
}

export type Scope = 'report' | 'triage' | 'admin';

/** What the signed-in key may do. */
export function can(scope: Scope | null, what: 'file' | 'triage' | 'admin'): boolean {
  const rank: Record<Scope, number> = { report: 1, triage: 2, admin: 3 };
  const need = { file: 1, triage: 2, admin: 3 }[what];
  return scope !== null && rank[scope] >= need;
}

/** The server's error message, or the HTTP status. */
export function describe(status: number, body: unknown): string {
  const b = body as { message?: string; error?: string } | null;
  if (b?.message) return b.message;
  if (status === 0) return 'The tracker did not answer (network or certificate).';
  return `HTTP ${status}${b?.error ? `: ${b.error}` : ''}`;
}
