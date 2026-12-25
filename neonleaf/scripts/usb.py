"""Physical USB fallback for a reader outside Wi-Fi range."""

import argparse
import json
import os
from pathlib import Path
import secrets
import time
import serial
from serial.tools import list_ports

MAC = "28:84:85:88:ce:28"


def connect():
    port = os.environ.get("SERIAL") or next(
        (
            p.device
            for p in list_ports.comports()
            if (p.serial_number or "").lower() == MAC
        ),
        "COM16",
    )
    if not any(
        p.device == port and (p.serial_number or "").lower() == MAC
        for p in list_ports.comports()
    ):
        raise SystemExit("Check SERIAL. The Neonleaf board is missing.")
    reader = serial.Serial(None, 115200, timeout=0.1, write_timeout=5)
    reader.dtr = reader.rts = False
    reader.port = port
    reader.open()
    return reader


def exchange(reader, **data):
    seq = secrets.randbits(31)
    line = json.dumps(
        dict(seq=seq, **data), ensure_ascii=False, separators=(",", ":")
    ).encode("utf-8")
    if len(line) > 8100:
        raise ValueError("Chunk too large")
    reader.write(b"\nNL1 " + line + b"\n")
    until = time.monotonic() + 24
    pending = bytearray()
    while time.monotonic() < until:
        if hasattr(reader, "in_waiting"):
            pending.extend(reader.read(max(1, reader.in_waiting)))
            if len(pending) > 32768:
                pending.clear()
            if not pending.endswith(b"\n"):
                continue
            reply = bytes(pending)
            pending.clear()
        else:
            reply = reader.readline()
        if b"NL1 {" not in reply:
            continue
        try:
            result = json.loads(
                reply[reply.index(b"NL1 {") + 4 :].split(b"\n", 1)[0].decode("utf-8")
            )
        except (UnicodeDecodeError, json.JSONDecodeError):
            continue
        if result.get("seq") == seq:
            del result["seq"]
            if "error" in result:
                raise SystemExit(result["error"])
            return result
    raise SystemExit(
        "No acknowledgement. Check the shelf before repeating the transfer."
    )


def send(reader, path):
    text = path.read_text(encoding="utf-8-sig").replace("\t", " ").strip()
    if (
        not text
        or len(text.encode("utf-8")) > 1_500_000
        or any(ord(c) < 32 and c != "\n" for c in text)
    ):
        raise SystemExit("Choose UTF-8 plain text up to 1.5 MB")
    offset = 0
    token = ""
    for start in range(0, len(text), 1500):
        chunk = text[start : start + 1500]
        result = exchange(
            reader,
            op="import",
            offset=offset,
            title=path.stem,
            upload=token,
            text=chunk,
            finish=start + len(chunk) == len(text),
        )
        offset += len(chunk.encode("utf-8"))
        if result["offset"] != offset:
            raise SystemExit("Offset mismatch")
        token = result.get("upload", "")
        if result.get("duplicate"):
            print("Already present as book", result["id"])
            return
        print(f"\r{offset} bytes", end="", flush=True)
    print(" saved as book", result["id"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("book", nargs="?", type=Path)
    parser.add_argument("--clock", action="store_true")
    parser.add_argument("--sync", action="store_true")
    args = parser.parse_args()
    with connect() as device:
        if args.clock or args.sync:
            print(
                exchange(
                    device, op="clock" if args.clock else "time", utc=int(time.time())
                )
            )
        print(exchange(device, op="probe"))
        if args.book:
            send(device, args.book)
