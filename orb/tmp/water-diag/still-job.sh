#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export OG_GFX_BACKEND=vulkan OG_OFF=0 OG_ON=99999 OG_TICKS=300; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
go() { local n=$1; shift; echo "== $n $*"; env "$@" timeout 240 ./lib --ignored --nocapture diag_still 2>&1 | grep -E "^GEOM|^SUB|^[SD] |panicked|test result|rror" > "$out/$n.txt"; tail -1 "$out/$n.txt"; }
go base A=1
go box OG_BOX=1
go stiff2 OG_STIFF=0.5
go stiff4 OG_STIFF=0.25
go dt2 OG_SUB=2 OG_STIFF=0.25 OG_VISC=0.5
go push OG_WG=push
go ends OG_WG=ends
go visc4 OG_VISC=4
go finebox OG_CELL=0.7 OG_BOX=1
go fined2 OG_CELL=0.7 OG_SUB=2 OG_STIFF=0.25 OG_VISC=0.5
exit 0
