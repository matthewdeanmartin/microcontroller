/** The same bundle runs on the API board, the future UI board and localhost. */
export function apiUrl(hostname: string, path: string): string {
  if (!path.startsWith('/') || path.startsWith('//')) throw new Error('Expected a local API path');
  return hostname === 'ops.local' ? `https://ops-api.local${path}` : path;
}
