import { bootstrapApplication } from '@angular/platform-browser';
import { provideBrowserGlobalErrorListeners, provideZonelessChangeDetection } from '@angular/core';
import { provideRouter, Routes, withComponentInputBinding } from '@angular/router';
import { App } from './app/app';
import { Issues } from './app/pages/issues';

// Path routing: the board serves index.html for every extension-less path.
const routes: Routes = [
  { path: '', component: Issues, title: 'Issues · ops.local' },
  { path: 'issues/:id', loadComponent: () => import('./app/pages/issue').then((m) => m.IssuePage), title: 'Issue · ops.local' },
  { path: 'new', loadComponent: () => import('./app/pages/new').then((m) => m.NewIssue), title: 'New issue · ops.local' },
  { path: 'tokens', loadComponent: () => import('./app/pages/tokens').then((m) => m.Tokens), title: 'Admin · ops.local' },
  { path: '**', redirectTo: '' },
];

bootstrapApplication(App, {
  providers: [provideBrowserGlobalErrorListeners(), provideZonelessChangeDetection(), provideRouter(routes, withComponentInputBinding())],
}).catch((err) => console.error(err));
