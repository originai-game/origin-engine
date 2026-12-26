#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
echo "== contracts carry"; for t in debris_does_not sparks_do_not scene_colliders; do timeout 400 ./w7new $t --include-ignored 2>&1 | grep -vE '^$|running|note:' | head -60; done
echo "== fluids order"; timeout 500 ./ordernew visual_fluid --include-ignored --test-threads=1 2>&1 | grep -E '^test |panicked' -A2
date -u; exit 0
