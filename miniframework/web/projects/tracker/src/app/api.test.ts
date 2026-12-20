import '@angular/compiler';
import { afterEach, expect, it, vi } from 'vitest';
import { Api } from './api';

afterEach(() => vi.unstubAllGlobals());
it('sends bearer-authenticated JSON and binary uploads to the API board from ops.local', async () => {
  vi.stubGlobal('location', { hostname: 'ops.local' });
  vi.stubGlobal('sessionStorage', { getItem: () => null });
  const fetch = vi.fn(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const api = new Api();
  api.key.set('test-only-token');
  await api.request('PATCH', '/api/v1/issues/1', { state: 'closed' });
  expect(fetch).toHaveBeenLastCalledWith('https://ops-api.local/api/v1/issues/1', expect.objectContaining({
    method: 'PATCH', headers: expect.objectContaining({ Authorization: 'Bearer test-only-token', 'Content-Type': 'application/json' }),
  }));
  const file = new Blob(['test bundle']);
  await api.upload('/api/v1/ota', file);
  expect(fetch).toHaveBeenLastCalledWith('https://ops-api.local/api/v1/ota', expect.objectContaining({
    method: 'POST', body: file, headers: expect.objectContaining({ Authorization: 'Bearer test-only-token', 'Content-Type': 'application/octet-stream' }),
  }));
});
