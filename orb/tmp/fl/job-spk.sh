#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for v in base new; do echo "== sparks $v"; timeout 200 ./$v sparks_do_not --include-ignored; echo "exit $?"; done
echo "== debris new"; timeout 200 ./new debris_does_not --include-ignored; echo "exit $?"
echo "== colliders"; timeout 300 ./new scene_colliders --include-ignored 2>&1 | grep -E '^test '
echo "== effects"; timeout 500 ./effects --include-ignored; echo "exit $?"
date -u; exit 0
