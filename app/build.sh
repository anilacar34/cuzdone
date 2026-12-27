#!/usr/bin/env bash
# Runs the tests, builds the app and puts it next to index.html, for working on the source.
# That copy keeps its data in this folder. To install Cuzdone, use install.sh.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo test
cargo build --release
install -m755 "$CARGO_TARGET_DIR/release/cuzdone" ../cuzdone
