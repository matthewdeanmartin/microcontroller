#!/usr/bin/env bash
set -euo pipefail
app=$(cd "$(dirname "$0")" && pwd)
# Unless set, the household Wi-Fi comes from the same file as the other apps'.
wifi=${MINIFRAMEWORK_ENV:-"$app/../../../mastomini/mastomini_rs/.env"}
setting() { [[ -f $wifi ]] && sed -nE "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" "$wifi" | tail -1 | tr -d '\r' | sed -E "s/[[:space:]]+$//; s/^([\"'])(.*)\1$/\2/"; }
export HOMEMAIL_SSID="${HOMEMAIL_SSID:-$(setting MASTOMINI_WIFI_SSID)}"
export HOMEMAIL_WIFI_PASSWORD="${HOMEMAIL_WIFI_PASSWORD:-$(setting MASTOMINI_WIFI_PASSWORD)}"
: "${HOMEMAIL_SSID:?Set the household Wi-Fi SSID}"
: "${HOMEMAIL_WIFI_PASSWORD:?Set the household Wi-Fi password}"
framework=${MINIFRAMEWORK_DIR:-"$app/../../miniframework"}
export PYTHONUTF8=1 CHIP=esp32s3 FLASH_SIZE=16MB APP_LIMIT=0x400000 NO_WEB=1
if command -v cygpath >/dev/null; then
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-C:/tmp/hmail}"
fi
bash "$framework/tools/certs.sh" "$app" homemail
exec bash "$framework/tools/build-firmware.sh" "$app" homemail-s3
