"""Chonkster only. A normal deploy writes the app slot exclusively."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
LOCAL = ROOT / ".local"
LOCAL.mkdir(exist_ok=True)
MAC = "80:f1:b2:d7:26:0e"
BACKUP = LOCAL / "backups" / "80f1b2d7260e-original.bin"
PORT = os.environ.get("SERIAL", "COM4")
OUT = Path(os.environ.get("THUMBOS_TARGET", "C:/tsh")) / "riscv32imafc-esp-espidf/release"
APP = LOCAL / "thumbos-p4.bin"
VOLUME = LOCAL / "initial-fat.bin"
IDF = Path("C:/Espressif/frameworks/esp-idf-v5.5.3")
IDFPY = "C:/Espressif/python_env/idf5.5_py3.11_env/Scripts/python.exe"
TOOL = [sys.executable, "-X", "utf8", "-m", "esptool", "--chip", "esp32p4"]
DEVICE = [*TOOL, "--port", PORT, "--baud", "921600"]


def run(*args, capture=False):
    p = subprocess.run(args, stdout=subprocess.PIPE if capture else None,
                       check=True, encoding="utf-8")
    if capture:
        print(p.stdout, flush=True)
    return p.stdout


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def images(initial):
    run(*TOOL, "elf2image", "--flash-mode", "dio", "--flash-freq", "80m",
        "--flash-size", "32MB", "--elf-sha256-offset", "0xb0", "--min-rev-full", "301",
        "--max-rev-full", "399", "-o", APP, OUT / "thumbos-p4")
    require(APP.stat().st_size <= 0x200000, "App exceeds partition.")
    # Generate from the checked-in CSV, then compare to IDF's actual build.
    table = LOCAL / "partitions.bin"
    run(IDFPY, "-X", "utf8", IDF / "components/partition_table/gen_esp32part.py",
        "--flash-size", "32MB", ROOT / "firmware/partitions.csv", table)
    builds = list(OUT.glob("build/esp-idf-sys-*/out/build/partition_table/partition-table.bin"))
    require(builds, "Missing ESP-IDF build output.")
    generated = max(builds, key=lambda p: p.stat().st_mtime_ns)
    require(generated.read_bytes() == table.read_bytes(), "Rebuild with matching partitions.")
    boot = generated.parent.parent / "bootloader/bootloader.bin"
    require(boot.stat().st_size <= 0x6000, "Bootloader overlaps partitions.")
    if initial:
        seed = LOCAL / "seed"
        for folder in ("Files", "Trash", "Staging"):
            (seed / folder).mkdir(exist_ok=True, parents=True)
        (seed / "Files/WELCOME.TXT").write_text(
            "Welcome to thumbOS on Chonkster!\nThis File Manager runs on the ESP32-P4.\n"
            "Files live on internal flash. The Windows computer supplies the display.\n",
            encoding="utf-8")
        run(IDFPY, "-X", "utf8", IDF / "components/fatfs/wl_fatfsgen.py",
            "--sector_size", "4096", "--partition_size", str(0xe00000),
            "--long_name_support", "--fat_count", "2", "--output_file", VOLUME, seed)
        require(VOLUME.stat().st_size == 0xe00000, "Unexpected FAT image length.")
    return boot, table


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--first-install", action="store_true")
    parser.add_argument("--images-only", action="store_true")
    args = parser.parse_args()
    boot, table = images(args.first_install)
    if args.images_only:
        return
    probe = run(*DEVICE, "flash-id", capture=True)
    require(MAC in probe and "revision v3.2" in probe and "32MB" in probe,
            "Unexpected board. No flash write.")
    security = run(*DEVICE, "get-security-info", capture=True)
    require(MAC in security and "Secure Boot: Disabled" in security and
            "Flash Encryption: Disabled" in security, "Unexpected security configuration.")
    files = ["0x700000", APP]
    if args.first_install:
        require(BACKUP.is_file() and BACKUP.stat().st_size == 0x2000000,
                "A full original flash backup is required.")
        require(hashlib.sha256(BACKUP.read_bytes()).hexdigest() == "c2d4ac0f25246b053d4d25f62580578a5f2b2a37002f7cda7a9d3a548702fde0", "Unexpected original image.")
        # Only an exact match to the original permits initializing storage.
        run(*DEVICE, "verify-flash", "0", BACKUP)
        print("Factory SHA256", hashlib.sha256(BACKUP.read_bytes()).hexdigest(), flush=True)
        files = ["0x2000", boot, "0x8000", table, *files, "0x1200000", VOLUME]
    else:
        run(*DEVICE, "verify-flash", "0x8000", table)
    run(*DEVICE, "write-flash", *files)
    run(*DEVICE, "verify-flash", *files)
    print("Verified app SHA256", hashlib.sha256(APP.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
