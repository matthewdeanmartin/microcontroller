// Dev-server proxy: the API goes to a tracker server, so the browser only
// talks to localhost:4200 (same origin, no CORS).
//
//   make run-tracker; make tracker-web-dev          -> desktop server on :8090
//   TRACKER=https://ops.local make tracker-web-dev  -> the board
const raw = (process.env['TRACKER'] ?? 'localhost:8090').trim();
const target = /^https?:\/\//i.test(raw) ? raw : `http://${raw}`;
console.log(`[proxy] /api, /.well-known, /trust, /ca -> ${target}`);

const route = {
  target,
  // The household CA is not in Node's trust store.
  secure: false,
  changeOrigin: true,
  proxyTimeout: 60_000,
  timeout: 60_000,
};

export default {
  '/api': route,
  '/.well-known': route,
  '/trust': route,
  '/ca': route,
};
