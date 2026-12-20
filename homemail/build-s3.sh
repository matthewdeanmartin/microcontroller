#!/usr/bin/env bash
set -euo pipefail
app=$(cd "$(dirname "$0")" && pwd)
: "${HOMEMAIL_SSID:?Set the household Wi-Fi SSID}"
: "${HOMEMAIL_WIFI_PASSWORD:?Set the household Wi-Fi password}"
framework=${MINIFRAMEWORK_DIR:-"$app/../miniframework"}
export PYTHONUTF8=1 CHIP=esp32s3 FLASH_SIZE=16MB APP_LIMIT=0x400000 NO_WEB=1
if command -v cygpath >/dev/null; then
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-C:/tmp/hmail}"
fi
bash "$framework/tools/certs.sh" "$app" homemail
exec bash "$framework/tools/build-firmware.sh" "$app" homemail-s3
