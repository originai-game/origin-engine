#!/bin/bash
set -eu
cd "$(dirname "$0")"
export OG_LANES=7 RAYON_NUM_THREADS=2 UV_THREADPOOL_SIZE=2 BUN_CONFIG_MAX_HTTP_REQUESTS=1 BUN_INSTALL_AUTO=disable OG_GFX_BACKEND=vulkan
unset COUNT
python3 cadence.py "${1:-bench}"
if [ $# -eq 0 ]; then python3 cadence.py push; fi
