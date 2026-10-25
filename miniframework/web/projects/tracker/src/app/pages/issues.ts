import { ChangeDetectionStrategy, Component, OnInit, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Api, IssueList, Label } from '../api';
import { EMPTY_FILTER, Filter, ago, filterFromParams, filterToParams, issuesQuery, labelParts, toggle } from '../logic';

@Component({
  selector: 'it-issues',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink],
  template: `
    <section class="card">
      <div class="toolbar">
        <div class="segmented" role="group" aria-label="State">
          @for (s of states; track s) {
            <button [class.on]="filter().state === s" (click)="set({ state: s })">{{ s }}</button>
          }
        </div>
        <form class="row" (submit)="$event.preventDefault(); set({ q: q.value })">
          <input #q class="search" type="search" placeholder="Search titles and text" [value]="filter().q" />
        </form>
        <select [value]="filter().priority" (change)="set({ priority: $any($event.target).value })" aria-label="Priority">
          <option value="">Any priority</option>
          @for (p of priorities; track p) { <option [value]="p">{{ p }}</option> }
        </select>
        @if (filter().labels.length || filter().q || filter().priority) {
          <button class="link" (click)="set(empty)">Clear filters</button>
        }
      </div>
      @if (labels().length) {
        <p class="labels">
          @for (l of labels(); track l.label) {
            <button class="pill" [class.on]="filter().labels.includes(l.label)" (click)="set({ labels: toggleLabel(l.label) })">
              <span class="muted">{{ part(l.label).prefix }}</span>{{ part(l.label).name }}
              <span class="muted small">{{ l.open }}</span>
            </button>
          }
        </p>
      }
    </section>

    @if (error()) { <p class="error">{{ error() }}</p> }
    @if (list(); as l) {
      <section class="card">
        <p class="muted small">{{ l.total }} {{ filter().state === 'all' ? '' : filter().state }} issue{{ l.total === 1 ? '' : 's' }}</p>
        @for (i of l.issues; track i.id) {
          <article class="issue-row">
            <span class="state" [class.closed]="i.state === 'closed'" [title]="i.state + (i.resolution ? ' (' + i.resolution + ')' : '')">
              {{ i.state === 'open' ? '●' : '✓' }}
            </span>
            <div class="grow">
              <a class="title" [routerLink]="['/issues', i.id]">{{ i.title }}</a>
              @if (i.priority) { <span class="pill prio" [attr.data-p]="i.priority">{{ i.priority }}</span> }
              @for (lab of i.labels; track lab) {
                <button class="pill" (click)="set({ labels: toggleLabel(lab) })"><span class="muted">{{ part(lab).prefix }}</span>{{ part(lab).name }}</button>
              }
              <div class="muted small">
                #{{ i.id }} · by {{ i.reporter }} · {{ ago(lastActivity(i)) }}
                @if (i.count > 1) { · <b>{{ i.count }} reports</b> }
                @if (i.comments) { · {{ i.comments }} comment{{ i.comments === 1 ? '' : 's' }} }
                @if (i.assignee) { · assigned to {{ i.assignee }} }
                @if (i.state === 'closed' && i.resolution) { · {{ i.resolution }} }
              </div>
            </div>
          </article>
        } @empty {
          <p class="empty">Nothing here. @if (filter().state === 'open') { All clear. }</p>
        }
      </section>
    } @else if (!error()) {
      <p class="muted">Loading…</p>
    }
  `,
})
export class Issues implements OnInit {
  private readonly api = inject(Api);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  readonly states = ['open', 'closed', 'all'] as const;
  readonly priorities = ['p0', 'p1', 'p2', 'p3'];
  readonly empty = EMPTY_FILTER;
  readonly ago = ago;
  readonly part = labelParts;
  readonly filter = signal<Filter>(EMPTY_FILTER);
  readonly list = signal<IssueList | null>(null);
  readonly labels = signal<Label[]>([]);
  readonly error = signal('');

  ngOnInit(): void {
    this.route.queryParams.subscribe((params) => {
      this.filter.set(filterFromParams(params));
      void this.load();
    });
  }

  lastActivity(i: { updated: number; last_seen: number }): number {
    return Math.max(i.updated, i.last_seen);
  }

  toggleLabel(label: string): string[] {
    return toggle(this.filter().labels, label);
  }

  set(change: Partial<Filter>): void {
    const next = { ...this.filter(), ...change };
    void this.router.navigate([], { queryParams: filterToParams(next) });
  }

  private async load(): Promise<void> {
    this.error.set('');
    try {
      const [list, labels] = await Promise.all([
        this.api.get<IssueList>(issuesQuery(this.filter())),
        this.api.get<{ labels: Label[] }>('/api/v1/labels'),
      ]);
      this.list.set(list);
      this.labels.set(labels.labels);
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    }
  }
}
