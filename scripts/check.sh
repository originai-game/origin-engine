#!/usr/bin/env bash
# quick: landing checks. full: functional checks with bindgen-only wasm and browsers.
# --all ignores previous passing input snapshots. --only STEP adds prerequisites.
set -eu -o pipefail
. "$(dirname "$0")/lib.sh"
cd "$OG_ROOT"
case "${1:-}" in --help|-h|--list) exec bun scripts/gate/run.ts "$@" ;; esac

og_temp_prepare "$OG_ROOT"
# Admission is shared, not a machine-wide work lock. Only this checkout's
# outputs are exclusive. GPU ownership is acquired by rendering children.
# A landing's recheck holds the landing queue: it is named so a measurement
# yields to it, takes the cores of a lone gate, and every other gate runs at
# a lower priority (nice 10) so the recheck is not slowed by first passes.
if [ -n "${OG_LANDING_RECHECK:-}" ]; then
  og_admission_acquire shared "landing recheck: gate $* ($PWD)"
else
  renice -n 10 -p $$ >/dev/null 2>&1 || true
  og_admission_acquire shared "gate $* ($PWD)"
fi
og_lock_acquire "$OG_TARGET_DIR" "gate $* ($PWD)"
export OG_TARGET_DIR
export OG_GATE_TREE="$(og_worktree_tree)"
# Pinned binaries (og-assets.json) are installed before any step reads or compiles them; a
# verified stat cache makes warm checks sub-second (docs/ci.md §The asset store).
bun scripts/assets.ts ensure >/dev/null
export OG_GATE_ASSETS_ENSURED=1
[ -f packages/engine/src/build-identity.ts ] || bun scripts/build-identity.ts . >/dev/null
# Heavy Cargo steps are serialized by scripts/gate/run.ts (max 1 at a time),
# so each gate takes its full share of cores instead of halving them for
# lightweight steps running alongside it.
if [ -z "${OG_GATE_THREADS:-}" ]; then
  og_cores="$(sysctl -n hw.perflevel0.logicalcpu 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || nproc)"
  og_gates=0
  [ -n "${OG_LANDING_RECHECK:-}" ] || for og_gate in "$og_gpu_root/admission/active/"*; do
    if [ -d "$og_gate" ] && og_owner_alive "$og_gate"; then og_gates=$((og_gates + 1)); fi
  done
  [ "$og_gates" -gt 0 ] || og_gates=1
  OG_GATE_THREADS=$((og_cores / og_gates))
  [ "$OG_GATE_THREADS" -ge 2 ] || OG_GATE_THREADS=2
fi
export OG_GATE_THREADS
export CARGO_BUILD_JOBS="$OG_GATE_THREADS"
export NEXTEST_TEST_THREADS="$OG_GATE_THREADS"
export RUST_TEST_THREADS="$OG_GATE_THREADS"
export RAYON_NUM_THREADS="$OG_GATE_THREADS"
bun scripts/gate/run.ts "$@" &
runner=$!
# Keep admission and target ownership until the scheduler drains its children.
stop() { kill -TERM "$runner" 2>/dev/null || true; wait "$runner" || true; exit "$1"; }
trap 'stop 130' INT
trap 'stop 143' TERM
wait "$runner"
