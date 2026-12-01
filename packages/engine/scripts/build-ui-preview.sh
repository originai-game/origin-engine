#!/bin/sh
# The UI without the game runtime: crates/og-ui-preview, the retained tree,
# the text stack and the renderer's paint pass built for
# wasm32-unknown-unknown and bound by wasm-bindgen, into dist/ui-preview
# (og-ui-preview.js and og-ui-preview_bg.wasm). src/ui/preview.ts loads it;
# it is never part of the engine's wasm, its size gate or a game's download.
# build.sh runs it after the engine's wasm; standalone it builds only this.
# Needs wasm-bindgen and wasm-opt (scripts/install-tools.sh --web). Honours
# CARGO_TARGET_DIR.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in /*|[A-Za-z]:[/\\]*) ;; *) target="$root/$target" ;; esac
build_env="$(bun "$root/scripts/build-env.ts" wasm 1 release)"
eval "$build_env"
# The shipping profile: its crates' own levels (og-ui-next and og-ui-paint at 3).
cargo build --locked --profile wasm -q --target wasm32-unknown-unknown -p og-ui-preview --lib
mkdir -p "$here/dist/ui-preview"
wasm-bindgen --target web --out-dir "$here/dist/ui-preview" --out-name og-ui-preview \
  "$target/wasm32-unknown-unknown/wasm/og_ui_preview.wasm"
wasm-opt -Os "$here/dist/ui-preview/og-ui-preview_bg.wasm" -o "$here/dist/ui-preview/og-ui-preview_bg.wasm"
