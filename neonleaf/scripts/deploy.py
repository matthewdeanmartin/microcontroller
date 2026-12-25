"""Neonleaf only. A normal deploy writes the app slot exclusively."""

import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
from serial.tools import list_ports

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
LOCAL = ROOT / ".local"
LOCAL.mkdir(exist_ok=True)
MAC = "28:84:85:88:ce:28"
BACKUP = ROOT.parent / "factory-backups/reader-before-28848588ce28-20261220.bin"

PORT = os.environ.get("SERIAL") or next(
    (p.device for p in list_ports.comports() if (p.serial_number or "").lower() == MAC),
    "COM16",
)
OUT = (
    Path(os.environ.get("NEONLEAF_TARGET", "C:/tmp/nl"))
    / "xtensa-esp32s3-espidf/release"
)
APP = LOCAL / "neonleaf.bin"
IDF = Path("C:/Espressif/frameworks/esp-idf-v5.5.3")
IDFPY = "C:/Espressif/python_env/idf5.5_py3.11_env/Scripts/python.exe"
TOOL = [sys.executable, "-X", "utf8", "-m", "esptool", "--chip", "esp32s3"]
DEVICE = [*TOOL, "--port", PORT, "--baud", "921600"]


def run(*args, capture=False):
    p = subprocess.run(
        args, stdout=subprocess.PIPE if capture else None, check=True, encoding="utf-8"
    )
    if capture:
        print(p.stdout, flush=True)
    return p.stdout


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def images():
    run(
        *TOOL,
        "elf2image",
        "--flash-mode",
        "dio",
        "--flash-freq",
        "80m",
        "--flash-size",
        "16MB",
        "--elf-sha256-offset",
        "0xb0",
        "-o",
        APP,
        OUT / "neonleaf",
    )
    require(APP.stat().st_size <= 0x300000, "App exceeds partition.")
    # Generate from the checked-in CSV, then compare to IDF's actual build.
    table = LOCAL / "partitions.bin"
    run(
        IDFPY,
        "-X",
        "utf8",
        IDF / "components/partition_table/gen_esp32part.py",
        "--flash-size",
        "16MB",
        ROOT / "partitions.csv",
        table,
    )
    builds = list(
        OUT.glob("build/esp-idf-sys-*/out/build/partition_table/partition-table.bin")
    )
    require(builds, "Missing ESP-IDF build output.")
    generated = max(builds, key=lambda p: p.stat().st_mtime_ns)
    require(
        generated.read_bytes() == table.read_bytes(),
        "Rebuild with matching partitions.",
    )

    return table


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--images-only", action="store_true")
    args = parser.parse_args()
    table = images()
    if args.images_only:
        return

    require(
        any(
            p.device == PORT and (p.serial_number or "").lower() == MAC
            for p in list_ports.comports()
        ),
        "Wrong adapter",
    )
    before = BACKUP.read_bytes()
    require(
        hashlib.sha256(before).hexdigest()
        == "5e97cfd609cf461406ddb4fec26227e520616dfb221f10369bff515404fd0403",
        "Missing verified backup",
    )
    probe = run(*DEVICE, "flash-id", capture=True)
    require(MAC in probe.lower() and "16MB" in probe, "Unexpected board")
    state = run(*DEVICE, "get-security-info", capture=True)
    require(
        MAC in state.lower()
        and "Secure Boot: Disabled" in state
        and "Flash Encryption: Disabled" in state,
        "Unexpected security state",
    )
    otadata = LOCAL / "slots.bin"
    # Both entries were confirmed valid. Sequence 3 selects ota_0.
    otadata.write_bytes(before[0x610000:0x612000])
    run(*DEVICE, "verify-flash", "0x8000", table, "0x610000", otadata)
    run(*DEVICE, "write-flash", "0x10000", APP)
    run(*DEVICE, "verify-flash", "0x10000", APP)
    print("Verified app SHA256", hashlib.sha256(APP.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
