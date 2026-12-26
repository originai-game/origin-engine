#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp __GL_SHADER_DISK_CACHE=0; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for k in 1 2; do for v in base new new2; do s=$(date +%s.%N); timeout 200 ./$v sparks_do_not --include-ignored 2>&1 | grep -E "^test result"; echo "$v $k $(echo "$(date +%s.%N) - $s" | bc)"; nvidia-smi --query-gpu=clocks.sm --format=csv,noheader; done; done
echo "== new2 all"; timeout 300 ./new2 scene_colliders --include-ignored 2>&1 | grep -E '^test '
exit 0
