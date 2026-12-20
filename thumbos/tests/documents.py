"""Run the native Rust client against the actual manager with a temporary store."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root.parents[1] / "remotestorage" / "scripts"))
target = os.environ.pop("CARGO_TARGET_DIR", "target/desktop")
from smoke import Harness, PASSWORD

with tempfile.TemporaryDirectory(prefix="documents-shoji-") as data:
    server = Harness(data)
    try:
        server.add("alice")
        server.start()
        env = dict(os.environ, SHOJI_TEST_URL=server.base, SHOJI_FIXTURE=PASSWORD,
                   CARGO_TARGET_DIR=target)
        subprocess.run(["cargo", "test", "--locked", "--bin", "shoji-server", "documents_round_trip",
                        "--", "--ignored", "--nocapture"], check=True, env=env, cwd=root)
    finally:
        server.stop()
