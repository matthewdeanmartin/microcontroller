import { expect, it } from 'vitest';
import { apiUrl } from './api-origin';
it('uses HTTPS API for reads, writes, uploads and diagnostics from the UI board', () => {
  for (const path of ['/api/v1/issues', '/api/v1/whoami', '/api/v1/ota', '/trust', '/.well-known/ops/health']) {
    expect(apiUrl('ops.local', path)).toBe(`https://ops-api.local${path}`);
  }
});
it('keeps the API board and local development same-origin', () => {
  for (const host of ['ops-api.local', 'localhost', '127.0.0.1']) {
    expect(apiUrl(host, '/api/v1/issues')).toBe('/api/v1/issues');
  }
});
it('does not accept an external URL as an API path', () => {
  expect(() => apiUrl('ops.local', '//other.local/')).toThrow();
  expect(() => apiUrl('ops.local', 'https://other.local/')).toThrow();
});
