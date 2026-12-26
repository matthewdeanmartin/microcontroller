"""Smoke test with one ephemeral pairing. No playback or persistent changes."""

from client import call, request

catalog = request("/.well-known/miniframework", key=None)[1]
assert catalog["app"] == "kotodama"
assert len(catalog["board"]["mac"]) == 17
assert any(v["rel"] == "shoji" for v in catalog["links"])
assert request("/.well-known/ops/health", key=None)[1]["status"] == "ok"
for key in (None, "tsuku"):
    assert request("/api/v1/state", key=key)[0] in (401, 403)
    for path in ["preview", "mute", "settings", "pair", "replay"]:
        assert request("/api/v1/" + path, {}, key)[0] in (401, 403)
assert request("/api/v1/speak", {"text": "No authorization"}, None)[0] == 401
assert request("/api/v1/speak", {"text": "Hi, E S P"}, "tsuku")[0] == 400
assert (
    request("/api/v1/speak", {"text": "Nobody", "room": "wrong-room"}, "tsuku")[0]
    == 409
)
assert request("/api/v1/settings", {"volume": 101})[0] == 400
body = call("pair", {})
s, _, cookie = request("/api/v1/login", body, None)
assert s == 200 and cookie.startswith("__Host-koto=")
assert request("/api/v1/login", body, None)[0] == 403
for page in ("home", "mixer", "history"):
    screen = request("/api/v1/shoji?page=" + page, key=None, cookie=cookie)[1]
    assert screen["account"] == "Paired" and len(screen["navigation"]) == 3
assert request("/api/v1/logout", {}, None, cookie=cookie)[0] == 200
assert request("/api/v1/state", key=None, cookie=cookie)[0] == 401
print(
    "TLS, discovery, health, role separation, validation, pairing, Shoji and logout passed."
)
