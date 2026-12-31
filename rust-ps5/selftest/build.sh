#!/usr/bin/env bash
# Builds the self-test title, PPSA99710.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
CARGO_TARGET_DIR=$PWD/../build/cargo ../cargo-ps5.sh build --release -j4
../build.sh ../build/cargo/x86_64-ps5-freebsd/release/libselftest.a PPSA99710 "Rust Self Test" \
    icon.png assets selftest.txt
