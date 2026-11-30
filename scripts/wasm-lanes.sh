#!/bin/sh
# The one lanes wasm build: the gate's wasm-build step (scripts/check.sh),
# packages/engine/scripts/build.sh and the determinism tool
# (the former test sample all run cargo through it, so the lanes
# modules the size gate measures are the ones that ship and the ones whose
# physics the determinism step compares (docs/web-export.md §Lanes).
#
#   scripts/wasm-lanes.sh CARGO_BUILD_ARGS...   cargo build ARGS for wasm32 with atomics
#   scripts/wasm-lanes.sh check CARGO_ARGS...   cargo check ARGS the same way (the
#                                               wasm-check step's lanes half)
#   scripts/wasm-lanes.sh --target-dir          print the target directory it builds in
#
# A lanes variant is a publish engine with wasm atomics (one per physics
# profile, scripts/wasm-crates.txt `lanes` lines): rayon on a pool
# of Workers sharing the module's memory (wasm-bindgen-rayon). Shared memory
# needs std rebuilt with atomics (-Z build-std, hence RUSTC_BOOTSTRAP on the
# stable toolchain rust-toolchain.toml pins, and its rust-src component), a
# memory imported and shared with a maximum (4 GiB, the same wasm32 ceiling
# as the single-threaded module: browsers reserve it but commit what the
# module grows to), and the TLS symbols wasm-bindgen's
# thread transform reads. Its own target directory (<target>/wasm-mt) keeps
# these RUSTFLAGS from invalidating the single-threaded wasm32 build; the 3D
# and 2D lanes modules share it (cargo keys each unit by its features, so
# they share std and every dependency and only og-physics, og-runtime and
# og-host-web's own units are built once per profile).
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in /*|[A-Za-z]:[/\\]*) ;; *) target="$root/$target" ;; esac
dir="$target/wasm-mt"
if [ "${1:-}" = --target-dir ]; then
  printf '%s\n' "$dir"
  exit 0
fi
command=build
if [ "${1:-}" = check ]; then
  command=check
  shift
fi
profile="${OG_WASM_PROFILE:-wasm-test}"
previous=''
for arg in "$@"; do
  [ "$previous" != --profile ] || profile="$arg"
  case "$arg" in --release) profile=release ;; --profile=*) profile="${arg#--profile=}" ;; esac
  previous="$arg"
done
build_env="$(bun "$root/scripts/build-env.ts" wasm 1 "$profile")"
eval "$build_env"
lanes_flags="-C target-feature=+atomics,+bulk-memory -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=4294967296 -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base"
# Shipping lanes historically override Cargo's default rustflags entirely.
# Keep that exact flag set; development and perf use their selected frontend.
case "$profile" in wasm|release) CARGO_ENCODED_RUSTFLAGS="$(printf '%s' "${RUSTFLAGS:-}" | tr ' ' '\037')" ;; esac
# Preserve encoded caller flags and the machine's frontend budget while adding
# lanes' target features. RUSTFLAGS alone loses to CARGO_ENCODED_RUSTFLAGS.
CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS:+$CARGO_ENCODED_RUSTFLAGS$(printf '\037')}$(printf '%s' "$lanes_flags" | tr ' ' '\037')"
export CARGO_ENCODED_RUSTFLAGS
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR="$dir" \
  exec cargo "$command" --target wasm32-unknown-unknown -Z build-std=panic_abort,std "$@"
