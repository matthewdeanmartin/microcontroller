import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { Api } from './api';
import { can } from './logic';

@Component({
  selector: 'it-root',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet, RouterLink, RouterLinkActive],
  template: `
    <header>
      <a class="brand" routerLink="/">ops.local issues</a>
      <nav>
        <a routerLink="/" routerLinkActive="on" [routerLinkActiveOptions]="{ exact: true }">Issues</a>
        @if (can(api.scope(), 'file')) { <a routerLink="/new" routerLinkActive="on">New issue</a> }
        @if (can(api.scope(), 'admin')) { <a routerLink="/tokens" routerLinkActive="on">Admin</a> }
      </nav>
      <div class="who">
        @if (api.who(); as who) {
          <span class="muted small">Signed in as <b>{{ who.name }}</b> ({{ who.scope }})</span>
          <button class="ghost" (click)="api.signOut()">Sign out</button>
        } @else if (signingIn()) {
          <form class="row" (submit)="signIn($event, key.value)">
            <input #key type="password" autocomplete="current-password" placeholder="Admin password or token" />
            <button class="primary">Sign in</button>
            <button type="button" class="ghost" (click)="signingIn.set(false)">Cancel</button>
          </form>
        } @else {
          <button class="ghost" (click)="signingIn.set(true)">Sign in</button>
        }
      </div>
    </header>
    @if (error()) { <p class="error banner">{{ error() }}</p> }
    <main><router-outlet /></main>
    <footer>
      <span>Anyone on the home network can read. Filing needs a token; changing issues needs a triage token.</span>
      <a [href]="api.url('/trust')" target="_blank" rel="noopener">Trust this board's certificate</a>
      <a [href]="api.url('/.well-known/ops/health')" target="_blank" rel="noopener">Health</a>
    </footer>
  `,
})
export class App {
  readonly api = inject(Api);
  readonly can = can;
  readonly signingIn = signal(false);
  readonly error = signal('');

  async signIn(event: Event, key: string): Promise<void> {
    event.preventDefault();
    this.error.set('');
    try {
      await this.api.signIn(key);
      this.signingIn.set(false);
    } catch (e) {
      this.error.set(e instanceof Error ? e.message : String(e));
    }
  }
}
