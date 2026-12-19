#!/usr/bin/env bash
# Formal & UB verification for pure-Rust core crates (Miri + Kani).
# Single source of truth for both standalone runs (`scripts/verify.sh`) and
# the gate steps (`scripts/check.sh miri`, `scripts/check.sh kani`).
# Usage: scripts/verify.sh [all|miri|kani]
set -eu -o pipefail
# shellcheck source-path=SCRIPTDIR
. "$(dirname "$0")/lib.sh"
cd "$OG_ROOT"

mode="${1:-all}"
case "$mode" in
  all|miri|kani) ;;
  -h|--help)
    og_say "Usage: scripts/verify.sh [all|miri|kani]"
    exit 0
    ;;
  *)
    og_err "verify.sh: unknown mode '$mode' (expected all, miri, or kani)"
    exit 2
    ;;
esac

if [ "${OG_GATE:-0}" != 1 ]; then
  og_lock_acquire "$OG_TARGET_DIR" "verify $mode ($PWD)"
fi

run_miri() {
  if ! cargo miri --version >/dev/null 2>&1; then
    og_err "verify.sh: miri not installed (run: rustup component add miri)"
    return 1
  fi
  og_say "verify: miri og-lanes (preemption stress)"
  MIRIFLAGS="${MIRIFLAGS:--Zmiri-preemption-rate=0.5}" cargo miri test -p og-lanes
  og_say "verify: miri og-core (--lib)"
  cargo miri test -p og-core --lib
  og_say "verify: miri og-blob (excluding opus NEON)"
  cargo miri test -p og-blob --lib -- --skip opus
  og_say "verify: miri og-ecs (--lib)"
  cargo miri test -p og-ecs --lib -- --skip 5000_nodes --skip 4000_named
  og_say "verify: miri og-audio (resample SIMD)"
  cargo miri test -p og-audio --lib -- resample
  og_say "verify: miri og-runtime (data_plane + host::codec)"
  cargo miri test -p og-runtime --lib -- data_plane
  cargo miri test -p og-runtime --lib -- host::codec
}

run_kani() {
  if ! cargo kani --version >/dev/null 2>&1; then
    og_err "verify.sh: kani not installed (run: scripts/install-tools.sh --dev --verify)"
    return 1
  fi
  og_say "verify: kani og-core"
  cargo kani -Z stubbing -p og-core
  og_say "verify: kani og-blob"
  cargo kani -Z stubbing -p og-blob
  og_say "verify: kani og-lanes"
  cargo kani -p og-lanes
  og_say "verify: kani og-ecs"
  cargo kani -p og-ecs
}

case "$mode" in
  miri) run_miri ;;
  kani) run_kani ;;
  all)
    run_miri
    run_kani
    ;;
esac
