"""Turn the built program into flash images. Never touches a board."""

import os
import shutil
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
LOCAL = ROOT / ".local"
LOCAL.mkdir(exist_ok=True)
OUT = (
    Path(os.environ.get("NEONLEAF_TARGET", "C:/tmp/nl"))
    / "xtensa-esp32s3-espidf/release"
)
APP = LOCAL / "neonleaf.bin"
IDF = Path("C:/Espressif/frameworks/esp-idf-v5.5.3")
IDFPY = "C:/Espressif/python_env/idf5.5_py3.11_env/Scripts/python.exe"
TOOL = [sys.executable, "-X", "utf8", "-m", "esptool", "--chip", "esp32s3"]


def run(*args):
    subprocess.run(args, check=True)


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

    # Where boardsafe (make image-check, update, relayout) looks for them.
    shutil.copyfile(APP, OUT / "neonleaf.bin")
    shutil.copyfile(table, OUT / "partition-table.bin")
    boot = generated.parent.parent / "bootloader/bootloader.bin"
    if boot.resolve() != (OUT / "bootloader.bin").resolve():
        shutil.copyfile(boot, OUT / "bootloader.bin")
    return table


if __name__ == "__main__":
    images()
