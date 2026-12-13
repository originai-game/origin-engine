#!/usr/bin/env bash
# Release preparation and size check, also called by release.sh pack's build.
# --development prepares functional modules; --perf uses the fixed timing profile.
set -u -o pipefail
. "$(dirname "$0")/lib.sh"
cd "$OG_ROOT" || exit 1
og_admission_acquire shared "release wasm ($PWD)"
og_lock_acquire "$OG_TARGET_DIR" "release wasm ($PWD)"
SKIP=3
WASM_TRIPLE=wasm32-unknown-unknown WASM_PROFILE_DEFAULT=wasm
case "${1:-}" in
  '') export OG_WASM_PROFILE=wasm ;;
  --development) export OG_WASM_PROFILE=wasm-test ;;
  --perf) export OG_WASM_PROFILE=perf ;;
  *) og_err 'usage: release-wasm.sh [--development|--perf]'; exit 2 ;;
esac
# The wasm job can run before any native package job in a fresh checkout.
cargo run -q -p og-idl --bin og-idl-gen || exit 1
export OG_WASM_VARIANTS=all
build_env="$(bun scripts/build-env.ts wasm)" || exit 1
eval "$build_env"
# The release wasm is the same bytes on any host (Linux or macOS, any user
# or checkout), so the frame archives pinned by hash rebuild anywhere:
# og-repro-rustc gives each wasm32 unit a crate id of its own identity
# instead of cargo's host-dependent one, and remaps the cargo and rustup
# homes, build-std's sources (to /rustc/<commit>, as rustc's own std) and
# the checkout (crates/og-repro-rustc, `reproducible`).
if [ "$OG_WASM_PROFILE" = wasm ]; then
  export RUSTC_WRAPPER=og-repro-rustc
  sysroot="$(rustc --print sysroot)" commit="$(rustc -vV | sed -n 's/^commit-hash: //p')"
  OG_WASM_REPRODUCIBLE="${RUSTUP_HOME:-$HOME/.rustup}=/rustup
${CARGO_HOME:-$HOME/.cargo}=/cargo
$sysroot/lib/rustlib/src/rust=/rustc/$commit
$OG_ROOT=/origin-engine
$OG_TARGET_DIR=/origin-engine/target"
  export OG_WASM_REPRODUCIBLE CARGO_CACHE_RUSTC_INFO=0
  og-repro-rustc rustc -vV 2>/dev/null | grep -qx 'og-wasm-reproducible: 1' \
    || { og_err "release wasm: og-repro-rustc is unavailable; run scripts/install-tools.sh"; exit 1; }
fi
skip_unchanged() { return 1; }
rule_wasm() { echo crates third_party Cargo.toml Cargo.lock rust-toolchain.toml .cargo scripts; }
. "$OG_ROOT/scripts/gate/commands.sh"
step_wasm_build && step_wasm_bindgen || exit 1
[ "$OG_WASM_PROFILE" = wasm ] || exit 0
# A development build (scripts/publish-dev.sh sets OG_SIZE_GATE_REPORT=1) reports the sizes; a release meets the budgets.
if [ "${OG_SIZE_GATE_REPORT:-}" = 1 ]; then
  step_size_gate || og_err "release wasm: over scripts/budgets.txt; a development build ships anyway"
else
  step_size_gate
fi
