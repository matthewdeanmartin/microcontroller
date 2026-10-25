import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { Api, Filed } from '../api';
import { can, parseLabels } from '../logic';

@Component({
  selector: 'it-new',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <section class="card narrow-wide">
      <h2>New issue</h2>
      @if (!can(api.scope(), 'file')) {
        <p class="muted">Sign in with a token or the admin password to file issues.</p>
      } @else {
        <form class="stack" (submit)="$event.preventDefault(); file(title.value, body.value, labels.value, priority.value)">
          <label>Title <input #title required maxlength="200" /></label>
          <label>Details <textarea #body rows="8" placeholder="What happened, what you expected, how to see it again"></textarea></label>
          <div class="row wrap">
            <label class="grow">Labels <input #labels placeholder="chore, board:mastomini" /></label>
            <label>Priority
              <select #priority>
                <option value="">None</option>
                @for (p of priorities; track p) { <option [value]="p">{{ p }}</option> }
              </select>
            </label>
          </div>
          @if (error()) { <p class="error">{{ error() }}</p> }
          <button class="primary" [disabled]="busy()">File it</button>
        </form>
      }
    </section>
  `,
})
export class NewIssue {
  readonly api = inject(Api);
  private readonly router = inject(Router);
  readonly can = can;
  readonly priorities = ['p0', 'p1', 'p2', 'p3'];
  readonly busy = signal(false);
  readonly error = signal('');

  async file(title: string, body: string, labels: string, priority: string): Promise<void> {
    this.busy.set(true);
    this.error.set('');
    try {
      const filed = await this.api.request<Filed>('POST', '/api/v1/issues', {
        title, body, labels: parseLabels(labels), priority, assignee: '', fingerprint: '',
      });
      await this.router.navigate(['/issues', filed.id]);
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    } finally {
      this.busy.set(false);
    }
  }
}
