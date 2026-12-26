"""Provision this workstation once. Only its credential digest goes in the image."""
from pathlib import Path
import hashlib
import secrets

folder = Path(__file__).resolve().parents[1] / ".local"
folder.mkdir(exist_ok=True)
for name in ("owner","sim-owner"):
    key = folder / name
    if not key.exists():
        with key.open("x",encoding="utf-8") as f:
            f.write(secrets.token_hex(32))
    token = key.read_text(encoding="utf-8").strip()
    assert len(token) == 64 and len(bytes.fromhex(token)) == 32
    digest = hashlib.sha256(token.encode("utf-8")).hexdigest()
    stamp = folder / (name+".sha256")
    if not stamp.exists() or stamp.read_text(encoding="utf-8") != digest:
        stamp.write_text(digest,encoding="utf-8")
