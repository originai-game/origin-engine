#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
timeout 300 ./new scene_colliders --include-ignored 2>&1 | grep -E '^test '
timeout 600 ./effects effects:: --include-ignored --test-threads=1 2>&1 | grep -E '^test |panicked' -A2; exit 0
