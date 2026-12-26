"""Local owner commands, authenticated using only this installation's files."""

from pathlib import Path
import http.client
import json
import ssl
import sys
import webbrowser

ROOT = Path(__file__).resolve().parent


def request(path, body=None, key="owner", host="127.0.0.1", port=9443, cookie=None):
    ctx = ssl.create_default_context(cafile=str(ROOT / "certs/household-ca.crt"))
    con = http.client.HTTPSConnection(host, port, timeout=4, context=ctx)
    headers = {"Accept": "application/json"}
    if key:
        token = (ROOT / ".local" / (key + ".token")).read_text(encoding="ascii").strip()
        headers["Authorization"] = "Bearer " + token
    if cookie:
        headers["Cookie"] = cookie
    if body is not None:
        headers["Content-Type"] = "application/json"
    try:
        con.request(
            "POST" if body is not None else "GET",
            path,
            json.dumps(body).encode("utf-8") if body is not None else None,
            headers,
        )
        res = con.getresponse()
        data = json.loads(res.read())
        return res.status, data, res.getheader("Set-Cookie", "").split(";")[0]
    finally:
        con.close()


def call(path, body=None, key="owner"):
    code, data, _ = request("/api/v1/" + path, body, key)
    if code != 200:
        raise RuntimeError(data.get("message", "Request refused"))
    return data


def main():
    verb = sys.argv[1]
    if verb in ("pair", "open"):
        code = call("pair", {})["code"]
        if verb == "open":
            webbrowser.open("https://127.0.0.1:9443/#pair=" + code)
        else:
            print("One use, three minutes:", code)
    elif verb in ("speak", "preview"):
        print(call(verb, {"text": " ".join(sys.argv[2:])}))
    elif verb == "status":
        state = call("state")
        print(
            state["settings"]["room"],
            "•",
            ", ".join(state["voices"]),
            "• muted",
            state["settings"]["muted"],
            "• quiet",
            state["quiet"],
        )
    elif verb in ("stop", "mute", "unmute"):
        print(call(verb, {}))
    else:
        raise SystemExit("Use open, pair, speak, preview, status, stop, mute or unmute")


if __name__ == "__main__":
    main()
