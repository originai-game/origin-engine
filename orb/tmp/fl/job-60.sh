#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for f in fluid water river volum collider debris softbody visual particles; do timeout 400 ./t-lib $f --include-ignored; echo "exit $f $?"; date -u; done
for f in puffs water fluid volum debris particle cloth soft supported_modules_compile; do timeout 400 ./t-it $f --include-ignored; echo "exit it-$f $?"; date -u; done; exit 0
