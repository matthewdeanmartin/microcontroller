#!/usr/bin/env bash
# Usage: bash tools/flash-s3.sh <app-dir> <bin-name> <PORT> --confirm-mac MAC
#            [--factory-backup FILE --factory-sha256 HEX | --previous-layout CSV]
#
# Flashes an ESP32-S3 (native USB-Serial/JTAG; esptool resets it into the
# loader itself) with an app built by tools/build-firmware.sh (CHIP=esp32s3):
# bootloader (0x0), partition table (0x8000), app (0x10000).
#
# Before writing anything it:
#   1. connects with --chip esp32s3 (any other chip is refused),
#   2. requires the board's MAC to match --confirm-mac, and
#   3. reads the board's partition table and requires either the built
#      layout (an update), or, with --factory-backup, exactly the table in
#      that verified full-flash backup (a first install over a vendor demo),
#      or, with --previous-layout, exactly this app's earlier table (a
#      one-time re-layout, e.g. to add OTA slots).
#
# A first install also erases NVS and PHY data (0x9000-0x10000): the demo's
# settings, which the backup keeps, would otherwise make our firmware refuse
# to start (miniframework never erases NVS on its own). Nothing else is erased.
#
# A re-layout erases `otadata` (boot the first slot) and every data partition
# whose offset or size changed (their old contents would not mount); NVS
# and any unchanged partition are kept.
set -euo pipefail
[[ $# -ge 5 ]] || { echo 'Usage: bash tools/flash-s3.sh <app-dir> <bin-name> <PORT> --confirm-mac MAC [--factory-backup FILE --factory-sha256 HEX]' >&2; exit 2; }
app=$(cd "$1" && pwd)
bin=$2
port=$3
shift 3
confirm_mac=
factory=()
previous_csv=
while [[ $# -gt 0 ]]; do
  case "$1" in
    --confirm-mac) [[ $# -ge 2 && -z $confirm_mac ]] || exit 2; confirm_mac=${2,,}; shift 2 ;;
    --factory-backup) [[ $# -ge 2 ]] || exit 2; factory+=(--factory-backup "$2"); shift 2 ;;
    --factory-sha256) [[ $# -ge 2 ]] || exit 2; factory+=(--factory-sha256 "$2"); shift 2 ;;
    --previous-layout) [[ $# -ge 2 ]] || exit 2; previous_csv=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done
[[ $confirm_mac =~ ^([0-9a-f]{2}:){5}[0-9a-f]{2}$ ]] || { echo 'A valid --confirm-mac is required.' >&2; exit 2; }
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out="${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR to the build directory}/xtensa-esp32s3-espidf/release"
python=python
[[ -x /c/Espressif/python_env/idf5.5_py3.11_env/Scripts/python.exe ]] && python=/c/Espressif/python_env/idf5.5_py3.11_env/Scripts/python.exe
esptool() { "$python" -m esptool --chip esp32s3 --port "$port" "$@"; }
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

for f in bootloader.bin partition-table.bin "$bin.bin"; do
  [[ -f $out/$f ]] || { echo "Missing $out/$f: build the firmware first." >&2; exit 1; }
done

probe=$(esptool --after no_reset read_mac 2>&1) || { echo "$probe" >&2; exit 1; }
mac=$(sed -n 's/^MAC: //p' <<<"$probe" | head -1)
mac=${mac//$'\r'/}
[[ -n $mac ]] || { tail -3 <<<"$probe" >&2; echo "No ESP32-S3 answered on $port." >&2; exit 1; }
echo "Board MAC: $mac"
[[ ${mac,,} == "$confirm_mac" ]] || { echo "MAC mismatch: expected $confirm_mac; nothing was written." >&2; exit 1; }

table=$(mktemp)
trap 'rm -f "$table" "$table.log" "$table.prev"' EXIT
esptool --before no_reset --after no_reset read_flash 0x8000 0xC00 "$(native "$table")" >"$table.log" 2>&1 || {
  cat "$table.log" >&2
  echo 'Could not read the partition table; nothing was written.' >&2
  exit 1
}
if [[ -n $previous_csv ]]; then
  # The earlier table as the board would hold it, from its CSV.
  gen=/c/Espressif/frameworks/esp-idf-v5.5.3/components/partition_table/gen_esp32part.py
  "$python" "$(native "$gen")" --flash-size 16MB "$(native "$previous_csv")" "$(native "$table.prev")" >/dev/null
  factory+=(--previous "$(native "$table.prev")")
fi
kind=$(PYTHONPATH="$(native "$script_dir/boardsafe/src")" uv run --no-project python -m boardsafe.first_install \
  "$(native "$table")" "$(native "$out/partition-table.bin")" "${factory[@]}")
echo "Partition check: $kind"

if [[ $kind == factory ]]; then
  echo 'First install over the backed-up factory demo: erasing its NVS and PHY data (0x9000-0x10000) only.'
  esptool --before no_reset --after no_reset erase_region 0x9000 0x7000
fi

if [[ $kind == relayout ]]; then
  # Each changed or new data partition (and otadata), from the new table.
  regions=$(PYTHONPATH="$(native "$script_dir/boardsafe/src")" uv run --no-project python - "$(native "$table.prev")" "$(native "$out/partition-table.bin")" <<'PY'
import sys
from boardsafe.flash import parse_partition_table
old = parse_partition_table(open(sys.argv[1], 'rb').read())
new = parse_partition_table(open(sys.argv[2], 'rb').read())
for name, (kind, sub, offset, size) in new.items():
    if kind == 1 and old.get(name) != (kind, sub, offset, size):
        print(f'{name} {offset:#x} {size:#x}')
PY
)
  while read -r name offset size; do
    [[ -n $name ]] || continue
    echo "Re-layout: erasing $name ($offset, $size)"
    esptool --before no_reset --after no_reset erase_region "$offset" "$size"
  done <<<"$regions"
fi

written=$(mktemp)
esptool --before no_reset --after hard_reset write_flash --flash_mode dio --flash_size 16MB \
  0x0 "$(native "$out/bootloader.bin")" 0x8000 "$(native "$out/partition-table.bin")" 0x10000 "$(native "$out/$bin.bin")" \
  2>&1 | tee "$written" || true
verified=$(grep -c 'Hash of data verified' "$written" || true)
rm -f "$written"
[[ $verified -eq 3 ]] || { echo "Only $verified of 3 images verified: flash again." >&2; exit 1; }
echo "Flashed and restarted. Its log: https://<board>/api/v1/log.txt"
