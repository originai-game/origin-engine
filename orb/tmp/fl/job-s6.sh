#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
echo "== contracts new"; for t in debris_does_not sparks_do_not; do timeout 300 ./new $t --include-ignored 2>&1 | grep -vE '^$|running|note:' | head -60; done
echo "== contracts base"; for t in debris_does_not sparks_do_not; do timeout 300 ./base $t --include-ignored 2>&1 | grep -E 'result|m/s' | head -70; done
for r in 1 2; do for v in base new; do echo "== cost $v"; timeout 300 ./$v debris_cost --include-ignored --nocapture 2>&1 | grep COST & p=$!; sleep 12; nvidia-smi --query-gpu=clocks.gr,utilization.gpu --format=csv,noheader; wait $p; done; done
for f in scene_colliders particles debris; do echo "== $f"; timeout 400 ./new $f --include-ignored 2>&1 | grep -E '^test |panicked' -A2; done
echo "== effects"; timeout 700 ./effects effects:: --include-ignored --test-threads=1 2>&1 | grep -E '^test |panicked' -A2
date -u; exit 0
