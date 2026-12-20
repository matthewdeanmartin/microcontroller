import { Injectable, computed, signal } from '@angular/core';
import { Scope, describe } from './logic';
import { apiUrl } from './api-origin';

export interface Comment { at: number; author: string; kind: 'comment' | 'occurrence' | 'event'; body: string }
export interface IssueSummary {
  id: number; title: string; state: 'open' | 'closed'; resolution: string; labels: string[];
  assignee: string; priority: string; reporter: string; created: number; updated: number;
  fingerprint: string; count: number; last_seen: number; comments: number;
}
export interface Issue extends Omit<IssueSummary, 'comments'> {
  body: string; closed: number; first_seen: number; comments: Comment[];
}
export interface IssueList { issues: IssueSummary[]; total: number }
export interface Label { label: string; open: number; total: number }
export interface Token { id: number; name: string; scope: string; created: number; prefix: string; last_used: number }
export interface OtaStatus { available: boolean; reason: string; running: string; trial: boolean; version: string; last: string }
export interface Filed { id: number; deduped: boolean; reopened: boolean; count: number; state: string }

export class ApiError extends Error {
  constructor(readonly status: number, message: string) {
    super(message);
  }
}

const KEY = 'tracker.key';

function read(): string {
  try {
    return sessionStorage.getItem(KEY) ?? '';
  } catch {
    return '';
  }
}

/**
 * The tracker's API on this site. Reading needs nothing; writing needs a
 * key: the admin password or a token, kept for this tab only.
 */
@Injectable({ providedIn: 'root' })
export class Api {
  readonly url = (path: string) => apiUrl(globalThis.location?.hostname ?? "", path);
  readonly key = signal(read());
  readonly who = signal<{ name: string; scope: Scope } | null>(null);
  readonly scope = computed(() => this.who()?.scope ?? null);

  constructor() {
    if (this.key()) void this.signIn(this.key()).catch(() => this.signOut());
  }

  async request<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = { Accept: 'application/json' };
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    if (this.key()) headers['Authorization'] = `Bearer ${this.key()}`;
    let response: Response;
    try {
      response = await fetch(this.url(path), { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    } catch {
      throw new ApiError(0, describe(0, null));
    }
    const text = await response.text();
    const data = text ? JSON.parse(text) : null;
    if (!response.ok) throw new ApiError(response.status, describe(response.status, data));
    return data as T;
  }

  /** POSTs a file as it is (an update bundle), with the signed-in key. */
  async upload<T>(path: string, file: Blob): Promise<T> {
    const headers: Record<string, string> = { Accept: 'application/json', 'Content-Type': 'application/octet-stream' };
    if (this.key()) headers['Authorization'] = `Bearer ${this.key()}`;
    let response: Response;
    try {
      response = await fetch(this.url(path), { method: 'POST', headers, body: file });
    } catch {
      throw new ApiError(0, describe(0, null));
    }
    const text = await response.text();
    const data = text ? JSON.parse(text) : null;
    if (!response.ok) throw new ApiError(response.status, describe(response.status, data));
    return data as T;
  }

  get<T>(path: string): Promise<T> {
    return this.request<T>('GET', path);
  }

  /** Checks a key with the server and keeps it for this tab. */
  async signIn(key: string): Promise<void> {
    this.key.set(key.trim());
    try {
      this.who.set(await this.get<{ name: string; scope: Scope }>('/api/v1/whoami'));
      sessionStorage.setItem(KEY, this.key());
    } catch (e) {
      this.key.set('');
      this.who.set(null);
      throw e;
    }
  }

  signOut(): void {
    this.key.set('');
    this.who.set(null);
    try {
      sessionStorage.removeItem(KEY);
    } catch {
      // Storage blocked: the key was only in memory.
    }
  }
}
