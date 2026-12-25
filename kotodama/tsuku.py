"""Provision only the speech-only key via Tsuku's existing pinned owner channel."""

import argparse
import importlib.util
import socket
import ssl
from ipaddress import ip_address
from client import ROOT, call


def voice_address():
    """Use a verified LAN IP because P4 mDNS resolution can time out."""
    ctx = ssl.create_default_context(cafile=str(ROOT / "certs/household-ca.crt"))
    leaf = ssl.PEM_cert_to_DER_cert(
        (ROOT / "certs/kotodama.crt").read_text(encoding="ascii")
    )
    with (
        socket.create_connection(("127.0.0.1", 9443), timeout=4) as sock,
        ctx.wrap_socket(sock, server_hostname="127.0.0.1") as tls,
    ):
        addresses = [
            ip_address(v)
            for k, v in tls.getpeercert()["subjectAltName"]
            if k == "IP Address"
        ]
    for ip in addresses:
        if ip.version != 4 or not ip.is_private or ip.is_loopback:
            continue
        with (
            socket.create_connection((str(ip), 443), timeout=4) as sock,
            ctx.wrap_socket(sock, server_hostname=str(ip)) as tls,
        ):
            if tls.getpeercert(binary_form=True) == leaf:
                return str(ip)
    raise SystemExit("Check the household Wi-Fi and the Kotodama LAN certificate.")


def main():
    args = argparse.ArgumentParser()
    args.add_argument("action", choices=["connect", "disconnect", "test"])
    opt = args.parse_args()
    spec = importlib.util.spec_from_file_location(
        "tsuku_client", ROOT.parent / "tsukumogami/scripts/client.py"
    )
    tsuku = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tsuku)
    if tsuku.LOCAL:
        raise SystemExit("Use the physical Tsuku.")
    if opt.action == "test":
        message = "Hello from Tsuku. The household voice connection is working."
        response, _ = tsuku.request("/api/v1/speak", {"text": message})
        print("Tsuku reported", response["room"], response["status"])
        events = call("state")["history"]
        if not any(e["source"] == "Tsuku" and e["text"] == message for e in events):
            raise SystemExit("No matching event on the local voice server")
        print("Verified the announcement in the Windows queue.")
    else:
        key = (
            (ROOT / ".local/tsuku.token").read_text(encoding="ascii").strip()
            if opt.action == "connect"
            else ""
        )
        reply, _ = tsuku.request(
            "/api/v1/voice-key", {"key": key, "host": voice_address() if key else ""}
        )
        print("Tsuku speech credential:", "enabled" if reply["enabled"] else "removed")


if __name__ == "__main__":
    main()
