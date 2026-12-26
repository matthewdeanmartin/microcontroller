from pathlib import Path
import secrets
import hashlib
directory=Path(__file__).resolve().parents[1]/".local"
directory.mkdir(exist_ok=True)
for name in ("owner","sim-owner"):
    path=directory/name
    if not path.exists():
        path.write_text(secrets.token_hex(32),encoding="utf-8")
    digest=hashlib.sha256(path.read_bytes()).hexdigest()
    check=directory/(name+".sha256")
    if check.exists() and check.read_text(encoding="utf-8")!=digest:
        raise SystemExit("Owner digest mismatch")
    if not check.exists():
        check.write_text(digest,encoding="utf-8")
