import { ChangeDetectionStrategy, Component, OnInit, inject, signal } from '@angular/core';
import { Api, OtaStatus, Token } from '../api';
import { ago, can } from '../logic';

@Component({
  selector: 'it-tokens',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <section class="card">
      <h2>Tokens</h2>
      @if (!can(api.scope(), 'admin')) {
        <p class="muted">Sign in with the admin password to manage tokens.</p>
      } @else {
        <p class="muted small">One token per reporter: a bot, a board, a script. <b>report</b> files and comments;
          <b>triage</b> also closes, labels and assigns. Each may make 240 writes an hour.</p>
        @if (made(); as m) {
          <div class="callout">
            <p>New token for <b>{{ m.name }}</b>. Copy it now: it is shown only once.</p>
            <p><code class="token">{{ m.secret }}</code></p>
            <button class="ghost" (click)="made.set(null)">Done</button>
          </div>
        }
        <form class="row wrap" (submit)="$event.preventDefault(); create(name.value, scope.value)">
          <input #name placeholder="Name, e.g. sre-bot" maxlength="48" required />
          <select #scope><option value="report">report</option><option value="triage">triage</option></select>
          <button class="primary" [disabled]="busy()">Create token</button>
        </form>
        @if (error()) { <p class="error">{{ error() }}</p> }
        <div class="table-wrap">
          <table>
            <thead><tr><th>Name</th><th>Scope</th><th>Starts</th><th>Created</th><th>Last used</th><th></th></tr></thead>
            <tbody>
              @for (t of tokens(); track t.id) {
                <tr>
                  <td>{{ t.name }}</td><td>{{ t.scope }}</td><td><code>{{ t.prefix }}…</code></td>
                  <td>{{ ago(t.created) }}</td><td>{{ t.last_used ? ago(t.last_used) : 'not since restart' }}</td>
                  <td><button class="danger ghost" [disabled]="busy()" (click)="revoke(t)">Revoke</button></td>
                </tr>
              } @empty { <tr><td colspan="6" class="muted">No tokens yet.</td></tr> }
            </tbody>
          </table>
        </div>
      }
    </section>

    @if (can(api.scope(), 'admin')) {
      <section class="card">
        <h2>Firmware</h2>
        @if (ota(); as o) {
          <dl class="small">
            <dt>Running</dt><dd>{{ o.version || '—' }} @if (o.running) { in {{ o.running }} } @if (o.trial) { <b>(on trial: kept after a healthy minute)</b> }</dd>
            @if (o.last) { <dt>Last update</dt><dd>{{ o.last }}</dd> }
          </dl>
          @if (o.available) {
            <p class="muted small">Choose a signed bundle (<code>.mfw</code>, from <code>make tracker-ota</code>'s build). The board checks
              the signature before writing, writes the spare slot, restarts into it, and goes back to this version by itself
              if the new one does not stay healthy for a minute.</p>
            <form class="row wrap" (submit)="$event.preventDefault(); install(file)">
              <input #file type="file" accept=".mfw" required />
              <button class="primary" [disabled]="busy()">Install update</button>
            </form>
          } @else {
            <p class="muted">Network updates are off: {{ o.reason }}.</p>
          }
        }
        @if (updateNote()) { <p>{{ updateNote() }}</p> }
      </section>
    }
  `,
})
export class Tokens implements OnInit {
  readonly api = inject(Api);
  readonly can = can;
  readonly ago = ago;
  readonly tokens = signal<Token[]>([]);
  readonly made = signal<{ name: string; secret: string } | null>(null);
  readonly busy = signal(false);
  readonly error = signal('');
  readonly ota = signal<OtaStatus | null>(null);
  readonly updateNote = signal('');

  ngOnInit(): void {
    void this.load();
    this.api.get<OtaStatus>('/api/v1/ota').then((o) => this.ota.set(o), () => undefined);
  }

  async install(input: HTMLInputElement): Promise<void> {
    const file = input.files?.[0];
    if (!file) return;
    if (!confirm(`Install ${file.name}? The tracker restarts and is away for about half a minute.`)) return;
    this.busy.set(true);
    this.updateNote.set(`Sending ${Math.round(file.size / 1024)} KiB…`);
    try {
      const done = await this.api.upload<{ version: string }>('/api/v1/ota', file);
      this.updateNote.set(`Installed ${done.version}. The board is restarting; reload this page in a minute.`);
    } catch (e) {
      this.updateNote.set(e instanceof Error ? e.message : String(e));
    } finally {
      this.busy.set(false);
    }
  }

  private async load(): Promise<void> {
    if (!can(this.api.scope(), 'admin')) return;
    try {
      this.tokens.set((await this.api.get<{ tokens: Token[] }>('/api/v1/tokens')).tokens);
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    }
  }

  private async run(work: () => Promise<void>): Promise<void> {
    this.busy.set(true);
    this.error.set('');
    try {
      await work();
      await this.load();
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    } finally {
      this.busy.set(false);
    }
  }

  create(name: string, scope: string): Promise<void> {
    return this.run(async () => {
      const made = await this.api.request<{ token: Token; secret: string }>('POST', '/api/v1/tokens', { name, scope });
      this.made.set({ name: made.token.name, secret: made.secret });
    });
  }

  revoke(t: Token): Promise<void> {
    if (!confirm(`Revoke ${t.name}? Anything using it stops being able to file.`)) return Promise.resolve();
    return this.run(() => this.api.request<void>('DELETE', `/api/v1/tokens/${t.id}`));
  }
}
