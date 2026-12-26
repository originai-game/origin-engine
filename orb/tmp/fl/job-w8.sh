#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for t in water river foam fluid; do echo "== $t"; timeout 500 ./w8 $t --include-ignored --test-threads=1 2>&1 | grep -E '^test |panicked|^error' -A2; done
date -u; exit 0
