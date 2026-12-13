#!/usr/bin/env bash
# Exclusive capture of a trusted project's native experiment. Pass the plan
# on stdin. The experiment itself checks simulation and hardware replay.
set -eu -o pipefail
. "$(dirname "$0")/lib.sh"
if [ "$#" != 1 ]; then
  og_err 'usage: scripts/experiment-gpu.sh PROJECT < plan.json'
  exit 2
fi
og_admission_acquire exclusive "experiment capture ($1)"
og_gpu_acquire_all "experiment capture ($1)"
export OG_ENGINE_PACKAGE="$OG_ROOT/packages/engine"
"$OG_TARGET_DIR/debug/og" experiment --project "$1" --input - --json
