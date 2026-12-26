#!/usr/bin/env bash
# quick (default): author Clippy, the shipped wasm feature sets' type check and TS checks.
# full: periodic runtime and host tests.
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
# Pinned binaries (og-assets.json) are installed before any step reads or compiles them; a
# verified stat cache makes warm checks sub-second.
bun scripts/assets.ts ensure crates packages templates tests >/dev/null
export OG_GATE_ASSETS_ENSURED=1
# Heavy Cargo steps are serialized; share the machine between admitted gates,
# not between a Cargo build and lightweight typechecking alongside it.
OG_BUILD_SHARES=0
[ -n "${OG_LANDING_RECHECK:-}" ] || for og_gate in "$og_gpu_root/admission/active/"*; do
  if [ -d "$og_gate" ] && og_owner_alive "$og_gate"; then OG_BUILD_SHARES=$((OG_BUILD_SHARES + 1)); fi
done
[ "$OG_BUILD_SHARES" -gt 0 ] || OG_BUILD_SHARES=1
export OG_BUILD_SHARES
[ -z "${OG_GATE_THREADS:-}" ] || export CARGO_BUILD_JOBS="$OG_GATE_THREADS"
og_build_env="$(bun scripts/build-env.ts native)"
eval "$og_build_env"
export OG_GATE_THREADS="$CARGO_BUILD_JOBS"
# Bootstrap ignored Rust and TS inputs without building an engine host.
sh scripts/gen-api.sh
# Only checked: a rewrite would touch files the change does not own, and move
# the engine's build identity, which leaves hosts already built stale. This
# virtual workspace's default excludes vendored path dependencies; --all would
# take them too.
cargo fmt -- --check -l || { og_err 'the files above are not formatted: run cargo fmt'; exit 1; }
OG_GATE_TREE="$(og_worktree_tree)"
export OG_GATE_TREE
bun scripts/gate/run.ts "$@" &
runner=$!
# Keep admission and target ownership until the scheduler drains its children.
stop() { kill -TERM "$runner" 2>/dev/null || true; wait "$runner" || true; exit "$1"; }
trap 'stop 130' INT
trap 'stop 143' TERM
wait "$runner"
