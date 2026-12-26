#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
date -u; nvidia-smi; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
export XDG_RUNTIME_DIR=/tmp
for b in a m n; do timeout 200 ./waters-$b "$out/shot-$b" shot sink-,line-lights-32,under-lights-32,coastal-lamps; echo "shot $b $?"; done
V=line-lights-0,line-lights-2,line-lights-8,line-lights-32,under-lights-2,under-lights-32,shadowed-2,shadowed-8
for k in 1 2 3; do for b in a m n; do timeout 200 ./waters-$b "$out/time-$b-$k" time $V; echo "time $b $k $? $(date -u +%T)"; done; done
# No lamp: the same build measured over and over, against the other in turn.
for k in 1 2 3 4 5 6 7 8; do o="a n"; [ $((k%2)) = 0 ] && o="n a"; for b in $o; do timeout 100 ./waters-$b "$out/none-$b-$k" time shadowed-0,sunken-0; done; done; echo "none $(date -u +%T)"
kill $smi
for t in water_light fluid_over_water volumetric; do timeout 300 ./tests $t --include-ignored; echo "exit $t $?"; done
for t in water volumetric fluid; do timeout 400 ./bank $t --include-ignored; echo "exit bank $t $?"; done
exit 0
