#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
echo "== sparks"; timeout 200 ./new sparks_do_not --include-ignored; echo "exit $?"
echo "== debris"; timeout 200 ./new debris_does_not --include-ignored; echo "exit $?"
echo "== colliders"; timeout 300 ./new scene_colliders --include-ignored 2>&1 | grep -E '^test '
echo "== particles"; timeout 300 ./new particles --include-ignored 2>&1 | grep -E '^test |panicked' -A3
echo "== effects"; timeout 600 ./effects effects:: --include-ignored --test-threads=1; echo "exit $?"
date -u; exit 0
