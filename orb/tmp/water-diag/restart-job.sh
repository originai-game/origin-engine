#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export OG_GFX_BACKEND=vulkan; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
go() { local n=$1; shift; echo "== $n $*"; env "$@" timeout 240 ./lib --ignored --nocapture diag_restart 2>&1 | grep -E "^GEOM|^R |panicked|test result|rror" > "$out/$n.txt"; tail -1 "$out/$n.txt"; }
go base A=1
go steady OG_OFF=9999 OG_ON=9999
go first OG_OFF=0 OG_ON=240
go calm OG_OFF=200 OG_ON=900 OG_TICKS=1200
go long OG_EXTRA=8
go fine OG_CELL=0.7
go longfine OG_EXTRA=5 OG_CELL=0.75
exit 0
