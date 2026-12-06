#!/bin/sh
# The web host's AV1 fallback (G3-2): crates/og-video-wasm, rav1d built for
# wasm32-wasip1 with simd128, into dist/av1/og-av1.wasm. The decoder Worker
# (src/web/video.ts) fetches it only where WebCodecs cannot decode AV1; it is
# never part of the engine's wasm, its size gate or a page's boot download.
# build.sh runs it after the engine's wasm; standalone it builds only this.
# Honours CARGO_TARGET_DIR (its own wasip1 directory under it).
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in /*|[A-Za-z]:[/\\]*) ;; *) target="$root/$target" ;; esac
build_env="$(bun "$root/scripts/build-env.ts" wasm 1 release)"
eval "$build_env"
# Release at opt-level 3 (rav1d's loops run every frame; z halves its speed),
# simd128 everywhere the fallback runs (every browser with VideoFrame has it).
# Keep this shipping module's previous output-affecting settings fixed across
# hosts, independent of native release tuning. Only compiler jobs scale.
CARGO_ENCODED_RUSTFLAGS="-C$(printf '\037')target-feature=+simd128"
export CARGO_ENCODED_RUSTFLAGS
cargo build --release -q --target wasm32-wasip1 \
  -p og-video-wasm --lib --target-dir "$target/wasip1"
mkdir -p "$here/dist/av1"
out="$here/dist/av1/og-cap-av1.wasm"
built="$target/wasip1/wasm32-wasip1/release/og_video_wasm.wasm"
cp "$built" "$out"
