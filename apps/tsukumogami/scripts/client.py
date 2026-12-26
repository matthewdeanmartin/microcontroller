"""Workstation bootstrap and read-only checks. Private credentials never enter a URL."""
from pathlib import Path
import http.client
import json
import os
import socket
import ssl
import sys

ROOT = Path(__file__).resolve().parents[1]
HOST = "tsuku.local"
LOCAL = os.environ.get("TSUKU_SIM") == "1"
IP = None


def request(path, data=None, auth=True, cookie=None, expected=200):
    global IP
    if LOCAL:
        con = http.client.HTTPConnection("127.0.0.1",3187,timeout=10)
    else:
        context = ssl.create_default_context(cafile=str(ROOT / "certs/household-ca.crt"))
        con = http.client.HTTPSConnection(HOST,timeout=12,context=context)
        if not IP:
            IP = os.environ.get("TSUKU_IP") or socket.gethostbyname(HOST)
        con.sock = context.wrap_socket(socket.create_connection((IP,443),timeout=12),server_hostname=HOST)
        if con.sock.getpeercert(binary_form=True)!=ssl.PEM_cert_to_DER_cert((ROOT/"certs/tsuku.crt").read_text(encoding="utf-8")):
            raise RuntimeError("Unexpected server certificate")
    headers = {"Accept":"application/json","Connection":"close"}
    if auth:
        headers["Authorization"] = "Bearer "+(ROOT/".local"/("sim-owner" if LOCAL else "owner")).read_text(encoding="utf-8").strip()
    if cookie:
        headers["Cookie"]=cookie
    if data is not None:
        headers["Content-Type"]="application/json"
    try:
        con.request("GET" if data is None else "POST",path,None if data is None else json.dumps(data).encode("utf-8"),headers)
        res=con.getresponse()
        raw=res.read()
        if res.status!=expected:
            raise RuntimeError(f"{path}: HTTP {res.status}, expected {expected}")
        return (json.loads(raw) if "json" in res.getheader("Content-Type","") else raw,res.getheader("Set-Cookie","").split(";")[0])
    finally:
        con.close()


def check():
    about,_=request("/.well-known/miniframework",auth=False)
    assert any(l["rel"]=="shoji" for l in about["links"])
    health,_=request("/.well-known/ops/health",auth=False)
    assert b"House journal" in request("/",auth=False)[0]
    request("/api/v1/state",auth=False,expected=401)
    screen,_=request("/api/v1/shoji",auth=False)
    assert screen["schema"]=="shoji.ui/1" and any(c["kind"]=="password" for c in screen["controls"])
    state,_=request("/api/v1/state")
    print("TLS board" if not LOCAL else "Desktop",IP or "loopback","health",health["status"],"clock",state["now"],"snapshot",state["seq"],"armed",state["armed"])
    print("API, browser, Shoji and owner authentication OK")


if __name__=="__main__":
    cmd=sys.argv[1] if len(sys.argv)>1 else "check"
    if cmd=="pair":
        print("One-time code for three minutes",request("/api/v1/pair",{})[0]["code"])
    elif cmd=="revoke":
        request("/api/v1/revoke",{})
        print("All sessions signed out")
    elif cmd in ("arm","arm-once","lock"):
        key=os.environ["OPENROUTER_API_KEY"] if cmd!="lock" else ""
        if LOCAL and key:
            raise SystemExit("Use the board for cloud trials")
        print(request("/api/v1/key",{"key":key,"persist":cmd=="arm"})[0])
    elif cmd in ("trust","forget"):
        print(request("/api/v1/peers",{"name":sys.argv[2],"allow":cmd=="trust"})[0])
    elif cmd=="check":
        check()
    else:
        raise SystemExit("Use check, pair, revoke, arm or lock")
