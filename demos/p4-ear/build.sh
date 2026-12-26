#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
pwsh -NoProfile -File ./build.ps1
