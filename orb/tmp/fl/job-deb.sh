#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for r in 1 2; do for v in base new; do echo "== cost $v"; timeout 200 ./$v debris_cost --include-ignored --nocapture | grep COST & p=$!; sleep 12; nvidia-smi --query-gpu=clocks.gr,utilization.gpu --format=csv,noheader; wait $p; done; done
echo "== contract new"; timeout 200 ./new debris_does_not --include-ignored; echo "exit $?"
echo "== contract base"; timeout 200 ./base debris_does_not --include-ignored 2>&1 | grep -E 'result|m/s' | head -60
for f in scene_colliders visual_fluid water_fluids; do echo "== $f"; timeout 400 ./new $f --include-ignored 2>&1 | grep -E '^test '; done
date -u; exit 0
