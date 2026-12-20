#!/usr/bin/env bash
# Neighboring services are needed for this test only, never to build Shoji.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target/desktop} PYTHONUTF8=1
mkdir -p .local
SHOJI_CONTRACT_DIR=$(mktemp -d .local/contract.XXXXXXXX)
export SHOJI_CONTRACT_DIR
cargo run --locked --manifest-path tests/contracts/Cargo.toml
cargo test --locked --bin shoji-server suite::
cargo run --locked --manifest-path tests/contracts/Cargo.toml -- mail
