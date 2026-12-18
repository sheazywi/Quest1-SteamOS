#!/bin/sh
# Build the host filter and the flat arm64 loader. No downloads or device access.
set -eu
out=${1:?usage: build.sh output-directory}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$out"
target=aarch64-unknown-none-softfloat
cargo build --offline --locked --release --bin q1pack
cargo rustc --offline --locked --release --target "$target" --features bare --bin q1boot -- \
    -C link-arg="-T$PWD/link.ld"
llvm-objcopy -O binary "$out/$target/release/q1boot" "$out/q1boot.bin"
