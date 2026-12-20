#!/usr/bin/env bash
# Screenshot regression set. Only uses local clients and never starts discovery.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target/desktop}
mkdir -p .local
dir=$(mktemp -d .local/desktop.XXXXXXXX)
export SHOJI_HOME="$dir"
export SHOJI_PREVIEW=--settings,menu
cargo build --locked --features eframe/__screenshot --bin shoji-server
restore() {
    cargo build --locked --bin shoji-server
}
trap restore EXIT
for style in 1 2 3.11 95 COW Turbo Commander; do
    file="$dir/$style.png"
    SHOJI_THEME=$style EFRAME_SCREENSHOT_TO="$file" timeout 15s "$CARGO_TARGET_DIR/debug/shoji-server.exe" --desktop
    [[ -s $file ]] || { echo "Failed to capture $style" >&2; exit 1; }
done
# Identical images indicate a blank frame or a failed switch.
[[ $(sha256sum "$dir"/*.png | cut -d' ' -f1 | sort -u | wc -l) -eq 7 ]]
echo "Seven offline desktop captures in $dir"

# Use disconnected data for each new app. One capture per client complements
# the in-process tests for each style and small window sizes.
for app in party bots town mail map find album signal neighborhood clock thermograph power doctor timer; do
    file="$dir/$app.png"
    SHOJI_PREVIEW="--$app" SHOJI_THEME=3.11 EFRAME_SCREENSHOT_TO="$file" timeout 15s "$CARGO_TARGET_DIR/debug/shoji-server.exe" --desktop
    [[ -s $file ]] || { echo "Failed to capture $app" >&2; exit 1; }
done
echo "Fourteen offline app captures in $dir"
