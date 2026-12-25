"""Windows loopback bookstore, USB owner transport and local library archive."""

import argparse
import json
import http.client
import secrets
import os
from urllib.parse import urlencode
import sys
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import catalog
import client
import usb

ROOT = client.ROOT
BASE = "http://127.0.0.1:3189"
BACKUPS = Path.home() / "Documents" / "Neonleaf"
LOCK = threading.Lock()
WIFI_LOCK = threading.Lock()
TRANSFER = client.TransferConnection()
KEY = secrets.token_urlsafe(32)
ACTIONS = "state control font contents import goals meta chapters style cover image export calendar".split()


def rpc(port, path, body):
    key = (ROOT / ".local/owner").read_text(encoding="utf-8").strip()
    data = json.dumps(
        {"path": path, "body": body}, ensure_ascii=False, separators=(",", ":")
    )
    ticket = ""
    while data:
        n = min(3600, len(data))
        while len(json.dumps(data[:n], ensure_ascii=False).encode("utf-8")) > 6700:
            n //= 2
        r = usb.exchange(
            port,
            op="desk",
            key=key,
            first=not ticket,
            ticket=ticket,
            part=data[:n],
            last=n == len(data),
        )
        ticket = r["ticket"]
        data = data[n:]
    out = [r["part"]]
    while r.get("more"):
        r = usb.exchange(port, op="desk", key=key, ticket=ticket)
        out.append(r["part"])
    return json.loads("".join(out))


def device(path, b, transport=None, address=None):
    if path not in ACTIONS:
        raise ValueError("Unsupported action")
    transport = transport or ("wifi" if WIFI else "usb")
    if transport in ("wifi", "direct"):
        try:
            with WIFI_LOCK:
                return client.request(
                    "/api/v1/" + path,
                    None if path == "state" else b,
                    address="192.168.4.1" if transport == "direct" else address,
                    reuse=TRANSFER if path in ("import", "export", "font") else None,
                )[0]
        except (OSError, http.client.HTTPException) as exc:
            raise ValueError(
                "Cannot reach Neonleaf over HTTPS. Check your connection and the address under Connect. Switch to USB if needed."
            ) from exc
    if transport != "usb":
        raise ValueError("Choose a reader connection.")
    with LOCK, usb.connect() as port:
        if path == "state":
            usb.exchange(port, op="time", utc=int(time.time()))
        return rpc(port, path, b)


def archive(path, b):
    BACKUPS.mkdir(parents=True, exist_ok=True)
    if path == "archives":
        return {
            "files": sorted(
                [p.name for p in BACKUPS.glob("Neonleaf-*.json")], reverse=True
            ),
            "folder": str(BACKUPS),
        }
    if path == "backup":
        if b.get("format") != "neonleaf.1" or not isinstance(b.get("books"), list):
            raise ValueError("Invalid backup")
        name = time.strftime("Neonleaf-%Y%m%d-%H%M%S-") + secrets.token_hex(2) + ".json"
        dest = BACKUPS / name
        tmp = dest.with_suffix(".tmp")
        tmp.write_text(json.dumps(b, ensure_ascii=False), encoding="utf-8")
        tmp.replace(dest)
        return {"name": name}
    name = b["name"]
    if name not in archive("archives", {})["files"]:
        raise ValueError("Unknown archive")
    return json.loads((BACKUPS / name).read_text(encoding="utf-8"))


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def respond(self, code, body):
        html = isinstance(body, bytes)
        if not html:
            body = json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode(
                "utf-8"
            )
        self.send_response(code)
        self.send_header(
            "Content-Type",
            ("text/html" if html else "application/json") + "; charset=utf-8",
        )
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Frame-Options", "DENY")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass

    def do_GET(self):
        if self.headers.get("Host") != BASE[7:]:
            return self.respond(403, {})
        if self.path == "/":
            return self.respond(200, (ROOT / "index.html").read_bytes())
        return self.api(False)

    def do_POST(self):
        self.api(True)

    def api(self, post):
        if (
            self.headers.get("Host") != BASE[7:]
            or self.headers.get("Origin", BASE) != BASE
            or not secrets.compare_digest(self.headers.get("X-Honya", ""), KEY)
        ):
            return self.respond(403, {"message": "Open this window with make honya."})
        try:
            n = int(self.headers.get("Content-Length", 0))
            if not 0 <= n <= 96_000_000:
                raise ValueError("Request too large")
            b = json.loads(self.rfile.read(n).decode("utf-8")) if post else {}
            if not self.path.startswith("/api/v1/"):
                return self.respond(404, {})
            path = self.path[8:]
            if not post and path != "state":
                return self.respond(405, {})
            if path == "ping":
                out = {"service": "honya", "wifi": WIFI}
            elif path == "pack":
                name = ["andika", "alegreya"][int(b["pack"])]
                out = {"data": (ROOT / "fonts" / (name + ".atlas")).read_bytes().hex()}
            elif path == "catalog":
                out = catalog.catalog(b)
            elif path == "details":
                out = catalog.details(b["key"])
            elif path == "download":
                out = catalog.download(b["key"])
            elif path == "article":
                out = catalog.article(b["url"])
            elif path in ("archives", "backup", "restore"):
                out = archive(path, b)
            else:
                out = device(
                    path,
                    b,
                    self.headers.get("X-Connection"),
                    self.headers.get("X-Reader-IP", "").strip(),
                )
            self.respond(200, out)
        except (Exception, SystemExit) as e:
            self.respond(
                400, {"message": str(e) or "Check the connection to Neonleaf."}
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--wifi", action="store_true")
    mode.add_argument("--direct", action="store_true")
    parser.add_argument("--no-browser", action="store_true")
    parser.add_argument("--open", action="store_true")
    args = parser.parse_args()
    WIFI = args.wifi or args.direct or client.LOCAL

    def launch(key):
        connection = "direct" if args.direct else "wifi" if WIFI else "usb"
        webbrowser.open(
            BASE
            + "/#"
            + urlencode(
                {
                    "desk": key,
                    "connection": connection,
                    "address": os.environ.get("NEONLEAF_IP", ""),
                }
            )
        )

    token = ROOT / ".local/honya.key"
    if not args.no_browser and token.exists():
        prev = token.read_text(encoding="ascii")
        con = http.client.HTTPConnection("127.0.0.1", 3189, timeout=2)
        try:
            con.request("POST", "/api/v1/ping", "{}", {"X-Honya": prev})
            result = json.loads(con.getresponse().read())
            if result.get("service") == "honya":
                launch(prev)
                sys.exit()
        except ConnectionRefusedError:
            pass
        finally:
            con.close()
    server = ThreadingHTTPServer(("127.0.0.1", 3189), Handler)
    token.write_text(KEY, encoding="ascii")
    print(
        "Honya on",
        BASE,
        "via",
        "Wi-Fi" if WIFI else "USB",
        "· backups in",
        BACKUPS,
        flush=True,
    )
    if not args.no_browser:
        launch(KEY)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
