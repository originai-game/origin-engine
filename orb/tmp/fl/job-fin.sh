#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for f in fluid water river; do timeout 400 ./bank-fin $f --include-ignored; echo "exit $f $?"; date -u; done; exit 0
