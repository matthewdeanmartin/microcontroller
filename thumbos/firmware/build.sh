#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
bash ../scripts/media-keys.sh
export PYTHONUTF8=1 MCU=esp32p4
export CARGO_TARGET_DIR="${THUMBOS_TARGET:-C:/tsh}"
export IDF_PATH="C:/Espressif/frameworks/esp-idf-v5.5.3"
export IDF_TOOLS_PATH=C:/Espressif ESP_IDF_TOOLS_INSTALL_DIR=fromenv
export IDF_PYTHON_ENV_PATH=C:/Espressif/python_env/idf5.5_py3.11_env
export ESP_ROM_ELF_DIR=C:/Espressif/tools/esp-rom-elfs/20241011
export PATH="/c/Espressif/frameworks/esp-idf-v5.5.3/tools:/c/Espressif/python_env/idf5.5_py3.11_env/Scripts:/c/Espressif/tools/cmake/3.30.2/bin:/c/Espressif/tools/ninja/1.12.1:/c/Espressif/tools/riscv32-esp-elf/esp-14.2.0_20251107/riscv32-esp-elf/bin:$PATH"
clang="$(cygpath -u "$USERPROFILE")/.rustup/toolchains/esp/xtensa-esp32-elf-clang/esp-clang/bin"
export LIBCLANG_PATH="$(cygpath -m "$clang/libclang.dll")"
export PATH="$clang:$PATH"
mkdir -p ../.local
# IDF 5.5.3 hardcodes exFAT off. Override just this component locally.
fat=../.local/fatfs
if [[ ! -f $fat/.exfat-5.5.3 ]]; then
    mkdir -p "$fat"
    cp -R "$IDF_PATH/components/fatfs/." "$fat/"
    sed -i -E 's/^#define FF_FS_EXFAT[[:space:]]+0/#define FF_FS_EXFAT 1/' "$fat/src/ffconf.h"
    grep -q '^#define FF_FS_EXFAT 1' "$fat/src/ffconf.h"
    touch "$fat/.exfat-5.5.3"
fi
export ESP_IDF_SDKCONFIG_DEFAULTS="$(cygpath -ma ../.local/p4.defaults)"
sed "s|partition[s].csv|$(cygpath -ma partitions.csv)|" sdkconfig.defaults > ../.local/next.defaults
echo "# thumbOS FAT + exFAT" >> ../.local/next.defaults
echo "# CSV $(cksum partitions.csv)" >> ../.local/next.defaults
# esp-idf-sys otherwise misses changes to the local C component.
cksum components/thumb_sd/* src/sd_bindings.h | sed 's/^/# /' >> ../.local/next.defaults
if ! cmp -s ../.local/{next,p4}.defaults; then cp ../.local/{next,p4}.defaults; fi
cargo +esp build --release --target riscv32imafc-esp-espidf -Z build-std=std,panic_abort "$@"
