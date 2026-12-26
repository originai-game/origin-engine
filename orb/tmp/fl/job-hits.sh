#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for v in new base; do echo "== $v"; timeout -k 5 420 ./$v goes_through --include-ignored --nocapture; echo "exit $?"; date -u; done
exit 0
