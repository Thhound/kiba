#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_ENCODED_RUSTFLAGS="$(printf '%s\037%s\037%s' "--remap-path-prefix=$PWD=/src/kiba" "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" "--remap-path-prefix=$HOME=/builder")"
if command -v ld.lld >/dev/null; then
  CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$(printf '\037%s' '-Clink-arg=-fuse-ld=lld')"
fi
cargo build --release --locked
