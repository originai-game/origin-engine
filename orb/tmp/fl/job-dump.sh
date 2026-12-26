#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp
for b in o n; do env CELL=0.2 SUB=2 VISC=1 BULK=false WIDE=3 SLOPE=0.08333 WAVE=1.2 W=64 H=36 TICKS=530 ONLY=170,300,440,441,442,443,444,470,500,530 timeout 200 ./tank-$b "$out/$b" > "$out/$b.log" 2>&1; echo "$b $?"; done
exit 0
