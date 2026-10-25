import { ChangeDetectionStrategy, Component, OnInit, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { Api, Issue } from '../api';
import { ago, can, labelParts, parseLabels } from '../logic';

@Component({
  selector: 'it-issue',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink],
  template: `
    <p><a routerLink="/">← All issues</a></p>
    @if (error()) { <p class="error">{{ error() }}</p> }
    @if (issue(); as i) {
      <section class="card">
        <h2>{{ i.title }} <span class="muted">#{{ i.id }}</span></h2>
        <p class="row wrap">
          <span class="pill state-pill" [class.closed]="i.state === 'closed'">{{ i.state }}{{ i.resolution ? ' · ' + i.resolution : '' }}</span>
          @if (i.priority) { <span class="pill prio" [attr.data-p]="i.priority">{{ i.priority }}</span> }
          @for (l of i.labels; track l) {
            <a class="pill" [routerLink]="['/']" [queryParams]="{ label: l }"><span class="muted">{{ part(l).prefix }}</span>{{ part(l).name }}</a>
          }
        </p>
        <dl class="small">
          <dt>Filed</dt><dd>{{ ago(i.created) }} by {{ i.reporter }}</dd>
          @if (i.count > 1) { <dt>Reports</dt><dd>{{ i.count }}, last {{ ago(i.last_seen) }}</dd> }
          @if (i.assignee) { <dt>Assigned</dt><dd>{{ i.assignee }}</dd> }
          @if (i.fingerprint) { <dt>Fingerprint</dt><dd><code>{{ i.fingerprint }}</code></dd> }
        </dl>
        @if (i.body) { <div class="body">{{ i.body }}</div> }
      </section>

      @if (triage()) {
        <section class="card">
          <h3>Triage</h3>
          <div class="toolbar">
            @if (i.state === 'open') {
              <select #res aria-label="Resolution">
                @for (r of resolutions; track r) { <option [value]="r">{{ r }}</option> }
              </select>
              <button class="primary" [disabled]="busy()" (click)="patch({ state: 'closed', resolution: res.value })">Close</button>
            } @else {
              <button [disabled]="busy()" (click)="patch({ state: 'open' })">Reopen</button>
            }
            <select [value]="i.priority" (change)="patch({ priority: $any($event.target).value })" aria-label="Priority">
              <option value="">No priority</option>
              @for (p of priorities; track p) { <option [value]="p">{{ p }}</option> }
            </select>
          </div>
          <form class="row wrap" (submit)="$event.preventDefault(); patch({ labels: parse(labels.value), assignee: who.value })">
            <label class="grow">Labels <input #labels [value]="i.labels.join(', ')" /></label>
            <label>Assignee <input #who [value]="i.assignee" /></label>
            <button [disabled]="busy()">Save</button>
          </form>
        </section>
      }

      <section class="card">
        <h3>History</h3>
        @for (c of i.comments; track $index) {
          <div class="entry" [attr.data-kind]="c.kind">
            <div class="muted small">
              <b>{{ c.author }}</b>
              {{ c.kind === 'occurrence' ? 'reported it again' : c.kind === 'event' ? '' : 'commented' }}
              · {{ ago(c.at) }}
            </div>
            <div class="body">{{ c.body }}</div>
          </div>
        } @empty { <p class="muted">No comments yet.</p> }
        @if (canComment()) {
          <form (submit)="$event.preventDefault(); comment(text)">
            <textarea #text rows="3" placeholder="Add a comment"></textarea>
            <button class="primary" [disabled]="busy()">Comment</button>
          </form>
        }
      </section>
    } @else if (!error()) {
      <p class="muted">Loading…</p>
    }
  `,
})
export class IssuePage implements OnInit {
  private readonly api = inject(Api);
  private readonly route = inject(ActivatedRoute);
  readonly resolutions = ['fixed', 'wontfix', 'duplicate', 'stale'];
  readonly priorities = ['p0', 'p1', 'p2', 'p3'];
  readonly ago = ago;
  readonly part = labelParts;
  readonly parse = parseLabels;
  readonly issue = signal<Issue | null>(null);
  readonly busy = signal(false);
  readonly error = signal('');
  readonly triage = computed(() => can(this.api.scope(), 'triage'));
  readonly canComment = computed(() => can(this.api.scope(), 'file'));

  ngOnInit(): void {
    this.route.paramMap.subscribe((p) => void this.load(Number(p.get('id'))));
  }

  private async load(id: number): Promise<void> {
    this.error.set('');
    try {
      this.issue.set(await this.api.get<Issue>(`/api/v1/issues/${id}`));
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    }
  }

  private async run(work: () => Promise<Issue>): Promise<void> {
    this.busy.set(true);
    this.error.set('');
    try {
      this.issue.set(await work());
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    } finally {
      this.busy.set(false);
    }
  }

  patch(change: Record<string, unknown>): Promise<void> {
    const id = this.issue()!.id;
    return this.run(() => this.api.request<Issue>('PATCH', `/api/v1/issues/${id}`, change));
  }

  async comment(text: HTMLTextAreaElement): Promise<void> {
    if (!text.value.trim()) return;
    const id = this.issue()!.id;
    await this.run(() => this.api.request<Issue>('POST', `/api/v1/issues/${id}/comments`, { body: text.value }));
    if (!this.error()) text.value = '';
  }
}
