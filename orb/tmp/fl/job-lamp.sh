#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
date -u; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
for k in 1 2 3; do for b in pre main; do for e in lamp dive; do
  # An empty cache each time.
  h=$(mktemp -d); mkdir -p $h/run; HOME=$h XDG_CACHE_HOME=$h/c XDG_RUNTIME_DIR=$h/run __GL_SHADER_DISK_CACHE_PATH=$h/gl timeout 200 ./warmth-$b $e warm "$out/w-$b-$e-$k" > "$out/w-$b-$e-$k.txt" 2>&1; echo "warmth $b $e $k $?"; rm -r $h "$out/w-$b-$e-$k"
done; done; done
kill $smi; exit 0
