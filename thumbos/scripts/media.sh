#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target/desktop}
cargo build --locked --bin shoji-media
mkdir -p .local
session=$(mktemp -d .local/media.XXXXXXXX)
trap 'rm -f "$session/shoji-media.exe"; rmdir "$session"' EXIT
cp "$CARGO_TARGET_DIR/debug/shoji-media.exe" "$session/"
"$session/shoji-media.exe" "$1"
