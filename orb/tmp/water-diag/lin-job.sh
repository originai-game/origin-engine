#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export OG_GFX_BACKEND=vulkan; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
still() { local n=$1; shift; echo "== $n $*"; env OG_OFF=0 OG_ON=99999 OG_TICKS=300 "$@" timeout 240 ./lib --ignored --nocapture diag_still 2>&1 | grep -E "^GEOM|^SUB|^[SD] |panicked|test result|rror" > "$out/$n.txt"; tail -1 "$out/$n.txt"; }
wet() { local n=$1; shift; echo "== $n $*"; env "$@" timeout 240 ./lib --ignored --nocapture diag_restart 2>&1 | grep -E "^GEOM|^R |panicked|test result|rror" > "$out/$n.txt"; tail -1 "$out/$n.txt"; }
still sbox OG_SYM=1 OG_BOX=1 OG_CELL=0.7
still sfine OG_SYM=1 OG_CELL=0.7
still slong OG_SYM=1 OG_TICKS=900
still llong OG_LIN=1.0 OG_TICKS=900
still kbox OG_LIN=1.0 OG_BOX=1 OG_CELL=0.7 OG_STIFF=0.5
still dbox OG_LIN=1.0 OG_BOX=1 OG_CELL=0.7 OG_SUB=2 OG_STIFF=0.25 OG_VISC=0.5
wet rs OG_SYM=1
exit 0
