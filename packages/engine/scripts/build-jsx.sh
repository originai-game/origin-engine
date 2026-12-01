#!/bin/sh
# The JSX compiler for hosts without the native addon: crates/og-jsx-wasm,
# nsh-jsx built for wasm32-unknown-unknown and bound by wasm-bindgen, into
# dist/jsx (og-jsx.js and og-jsx_bg.wasm). src/jsx.ts loads it; it is never
# part of the engine's wasm, its size gate or a page's boot download.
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
# The compile runs once per saved module: the shipping profile's size
# setting, not the frame loops' speed.
cargo build --locked --profile wasm -q --target wasm32-unknown-unknown -p og-jsx-wasm --lib
mkdir -p "$here/dist/jsx"
wasm-bindgen --target web --out-dir "$here/dist/jsx" --out-name og-jsx \
  "$target/wasm32-unknown-unknown/wasm/og_jsx_wasm.wasm"
wasm-opt -Os "$here/dist/jsx/og-jsx_bg.wasm" -o "$here/dist/jsx/og-jsx_bg.wasm"
