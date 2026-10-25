import { describe as group, expect, it } from 'vitest';
import { EMPTY_FILTER, ago, can, describe, filterFromParams, filterToParams, issuesQuery, labelParts, parseLabels, toggle } from './logic';

group('tracker logic', () => {
  it('asks the API only for what is set', () => {
    expect(issuesQuery(EMPTY_FILTER)).toBe('/api/v1/issues?state=open&limit=100');
    const q = issuesQuery({ state: 'all', labels: ['sre', 'board:gm'], q: ' crash ', priority: 'p1', assignee: '' });
    expect(q).toBe('/api/v1/issues?state=all&limit=100&label=sre%2Cboard%3Agm&q=crash&priority=p1');
  });

  it('round-trips a filter through the page URL', () => {
    const f = filterFromParams({ state: 'closed', label: 'sre,chore', q: 'tls' });
    expect(f).toEqual({ state: 'closed', labels: ['chore', 'sre'], q: 'tls', priority: '', assignee: '' });
    expect(filterToParams(EMPTY_FILTER)).toEqual({ state: null, label: null, q: null, priority: null, assignee: null });
    expect(filterFromParams({ state: 'bogus' }).state).toBe('open');
  });

  it('normalizes labels like the server', () => {
    expect(parseLabels('sre, Board:gamematcher  sre')).toEqual(['board:gamematcher', 'sre']);
    expect(toggle(['sre'], 'chore')).toEqual(['chore', 'sre']);
    expect(toggle(['chore', 'sre'], 'sre')).toEqual(['chore']);
    expect(labelParts('runbook:crash')).toEqual({ prefix: 'runbook:', name: 'crash' });
    expect(labelParts('sre')).toEqual({ prefix: '', name: 'sre' });
  });

  it('says how long ago in words', () => {
    const now = Date.UTC(2026, 9, 24, 12);
    expect(ago(now - 10_000, now)).toBe('just now');
    expect(ago(now - 5 * 60_000, now)).toBe('5 min ago');
    expect(ago(now - 3 * 3_600_000, now)).toBe('3 h ago');
    expect(ago(now - 5 * 86_400_000, now)).toBe('5 days ago');
    expect(ago(now - 90 * 86_400_000, now)).toBe('2026-07-26');
    expect(ago(0, now)).toBe('—');
  });

  it('gates actions by scope', () => {
    expect(can(null, 'file')).toBe(false);
    expect(can('report', 'file')).toBe(true);
    expect(can('report', 'triage')).toBe(false);
    expect(can('triage', 'triage')).toBe(true);
    expect(can('triage', 'admin')).toBe(false);
    expect(can('admin', 'admin')).toBe(true);
  });

  it('turns failures into sentences', () => {
    expect(describe(400, { error: 'bad_request', message: 'title: 1 to 200 bytes' })).toBe('title: 1 to 200 bytes');
    expect(describe(0, null)).toContain('did not answer');
    expect(describe(502, { error: 'bad_gateway' })).toBe('HTTP 502: bad_gateway');
  });
});
