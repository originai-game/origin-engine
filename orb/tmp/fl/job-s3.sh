#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u
timeout 900 ./effects effects --include-ignored --test-threads=1; echo "exit $?"; exit 0
