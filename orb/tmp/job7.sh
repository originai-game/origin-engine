#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
date -u; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
export XDG_RUNTIME_DIR=/tmp
for b in n p; do timeout 300 ./waters-$b "$out/shot-$b" shot sink-,-lights-32,coastal-lamps,lake-front,glacial-lamps,sea-back,level-coastal; echo "shot $b $?"; done
for k in 1 2 3 4 5 6; do o="a n p"; [ $((k%2)) = 0 ] && o="p n a"; for b in $o; do timeout 200 ./waters-$b "$out/none-$b-$k" time shadowed-0,sunken-0,line-lights-0,crest-sea; done; done; echo "none $(date -u +%T)"
for k in 1 2 3; do for b in a n p; do timeout 200 ./waters-$b "$out/time-$b-$k" time shadowed-2,shadowed-8,line-lights-2,line-lights-8,line-lights-32,under-lights-2,under-lights-32; done; done
kill $smi
for t in water_light fluid_over_water volumetric; do timeout 300 ./tests $t --include-ignored; echo "exit $t $?"; done
for t in water volumetric fluid; do timeout 400 ./bank $t --include-ignored; echo "exit bank $t $?"; done
exit 0
