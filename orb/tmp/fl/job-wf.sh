#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for t in a_river_carries; do echo "== $t"; OG_FOAM_DUMP=$out/gpu timeout 500 ./w8 $t --include-ignored --nocapture --test-threads=1 2>&1; done
date -u; exit 0
