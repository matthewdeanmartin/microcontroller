"""Workstation bootstrap and read-only checks. Private credentials never enter a URL."""

from pathlib import Path
import http.client
import json
import ipaddress
import os
import select
import time
import socket
import ssl
import sys

ROOT = Path(__file__).resolve().parents[1]
HOST = "neonleaf.local"
LOCAL = os.environ.get("NEONLEAF_SIM") == "1"
IP = None


class TransferConnection:
    """One pinned TLS connection for consecutive chunks. Caller holds a lock."""

    def __init__(self):
        self.saved = None

    def take(self, target):
        if self.saved:
            (host, last, con), self.saved = self.saved, None
            sock = con.sock
            if (
                host == target
                and time.monotonic() - last < 5
                and sock
                and not select.select([sock], [], [], 0)[0]
            ):
                return con
            con.close()
        return None


def request(
    path, data=None, auth=True, cookie=None, expected=200, address=None, reuse=None
):
    global IP
    target = address or IP or os.environ.get("NEONLEAF_IP") or HOST
    con = reuse.take(target) if reuse and not LOCAL else None
    if LOCAL:
        con = http.client.HTTPConnection("127.0.0.1", 3188, timeout=10)
    elif con is None:
        context = ssl.create_default_context(
            cafile=str(ROOT / "certs/household-ca.crt")
        )
        con = http.client.HTTPSConnection(HOST, timeout=12, context=context)
        ip = ipaddress.IPv4Address(
            socket.gethostbyname(HOST) if target == HOST else target
        )
        if not ip.is_private or ip.is_loopback or ip.is_link_local or ip.is_unspecified:
            raise ValueError("Enter the reader's private IPv4 address.")
        con.sock = context.wrap_socket(
            socket.create_connection((str(ip), 443), timeout=7), server_hostname=HOST
        )
        if con.sock.getpeercert(binary_form=True) != ssl.PEM_cert_to_DER_cert(
            (ROOT / "certs/neonleaf.crt").read_text(encoding="utf-8")
        ):
            con.close()
            raise RuntimeError("Unexpected server certificate")
    headers = {
        "Accept": "application/json",
        "Connection": "keep-alive" if reuse else "close",
    }
    if auth:
        headers["Authorization"] = (
            "Bearer "
            + (ROOT / ".local" / ("sim-owner" if LOCAL else "owner"))
            .read_text(encoding="utf-8")
            .strip()
        )
    if cookie:
        headers["Cookie"] = cookie
    if data is not None:
        headers["Content-Type"] = "application/json"
    try:
        con.request(
            "GET" if data is None else "POST",
            path,
            None
            if data is None
            else json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode(
                "utf-8"
            ),
            headers,
        )
        res = con.getresponse()
        raw = res.read()
        if res.status != expected:
            raise RuntimeError(f"{path}: HTTP {res.status}, expected {expected}")
        result = (
            json.loads(raw) if "json" in res.getheader("Content-Type", "") else raw,
            res.getheader("Set-Cookie", "").split(";")[0],
        )
        if reuse and not LOCAL and con.sock and not res.will_close:
            reuse.saved = (target, time.monotonic(), con)
            con = None
        return result
    finally:
        if con:
            con.close()


if __name__ == "__main__":
    if sys.argv[1:] == ["revoke"]:
        request("/api/v1/revoke", {})
        print("All sessions and remembered browsers revoked.")
    elif sys.argv[1:] == ["pair"]:
        print("Single-use code", request("/api/v1/pair", {})[0]["code"])
    else:
        s = request("/api/v1/state")[0]
        print(
            "Books",
            len(s["books"]),
            "Bytes",
            s["used"],
            "Frames",
            s["frames"],
            "Touch chip",
            s["touch_chip"],
            "Taps",
            s["touches"],
        )
