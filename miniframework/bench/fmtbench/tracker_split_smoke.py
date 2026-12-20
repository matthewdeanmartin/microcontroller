"""Local split-host browser check; never calls the physical boards.

Start ops_web on 127.0.0.1:8091 and a disposable tracker desktop instance on
127.0.0.1:18090 (default test password admin), then run:
    uv run python -m fmtbench.tracker_split_smoke

Loopback proxies preserve real Origin/preflight headers. Chromium maps the
two .local names to loopback for this process only. Local certificate trust
is bypassed here; use boardsafe for strict live certificate verification.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import http.client
import ssl
import threading

from playwright.sync_api import sync_playwright


def main() -> None:
    root = Path(__file__).resolve().parents[2]
    preflights: set[str] = set()
    for port, app in [(8091, 'ops_web'), (18090, 'issue_tracker')]:
        connection = http.client.HTTPConnection('127.0.0.1', port, timeout=5)
        connection.request('GET', '/api/v1/sys?fmt=json')
        response = connection.getresponse()
        import json
        assert json.loads(response.read())['app'] == app
        connection.close()

    class Proxy(BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def forward(self):
            host = self.headers.get('Host', '').split(':')[0]
            assert host in ('ops.local', 'ops-api.local'), host
            port = 18090 if host == 'ops-api.local' else 8091
            if self.command == 'OPTIONS':
                preflights.add(self.headers.get('Origin', ''))
            headers = dict(self.headers)
            headers['Connection'] = 'close'
            data = self.rfile.read(int(self.headers.get('Content-Length', 0)))
            upstream = http.client.HTTPConnection('127.0.0.1', port, timeout=10)
            upstream.request(self.command, self.path, body=data, headers=headers)
            response = upstream.getresponse()
            body = response.read()
            self.send_response(response.status)
            for key, value in response.getheaders():
                if key.lower() not in ('connection', 'transfer-encoding', 'content-length'):
                    self.send_header(key, value)
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            upstream.close()

        do_GET = do_POST = do_PATCH = do_OPTIONS = forward

    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(root / 'apps/ops_web/certs/ops.crt', root / 'apps/ops_web/certs/ops.key')
    api_context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    api_context.load_cert_chain(root / 'apps/issue_tracker/certs/ops-api.crt', root / 'apps/issue_tracker/certs/ops-api.key')

    def sni(sock, name, _context):
        if name == 'ops-api.local':
            sock.context = api_context

    context.set_servername_callback(sni)
    servers = [ThreadingHTTPServer(('127.0.0.1', 80), Proxy), ThreadingHTTPServer(('127.0.0.1', 443), Proxy)]
    servers[1].socket = context.wrap_socket(servers[1].socket, server_side=True)
    for server in servers:
        threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch(args=[
                '--host-resolver-rules=MAP ops.local 127.0.0.1, MAP ops-api.local 127.0.0.1',
                '--no-proxy-server',
            ])
            for origin in ('http://ops.local', 'https://ops.local'):
                session = browser.new_context(ignore_https_errors=True)
                page = session.new_page()
                errors = []
                page.on('pageerror', lambda error: errors.append(str(error)))
                page.goto(origin)
                page.get_by_text('Nothing here.', exact=False).wait_for()
                page.get_by_role('button', name='Sign in', exact=True).click()
                page.get_by_placeholder('Admin password or token').fill('admin')
                page.get_by_role('button', name='Sign in', exact=True).click()
                page.get_by_text('Signed in as', exact=False).wait_for()
                assert page.get_by_role('link', name='Health', exact=True).get_attribute('href') == 'https://ops-api.local/.well-known/ops/health'
                # A nonexistent issue gives a readable API error, proving
                # PATCH + Authorization preflight and response CORS work.
                status = page.evaluate("""async () => {
                    const r = await fetch('https://ops-api.local/api/v1/issues/999999', {
                        method: 'PATCH', headers: {'Authorization': 'Bearer admin', 'Content-Type': 'application/json'},
                        body: JSON.stringify({title: 'local smoke'})
                    });
                    await r.json(); return r.status;
                }""")
                assert status == 404, status
                assert origin in preflights, preflights
                assert not errors, errors
                session.close()
                print(f'PASS {origin}: Angular, cross-origin reads, sign-in, PATCH preflight/error')
            browser.close()
    finally:
        for server in servers:
            server.shutdown()
            server.server_close()


if __name__ == '__main__':
    main()
