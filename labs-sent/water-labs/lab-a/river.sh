#!/bin/sh
set -eu
export OG_GFX_BACKEND=vulkan
out=${1:-og-out/river}
mkdir -p "$out"
"${OG_BIN:-og}" run . --headless --size 1920x1080 --out "$out" --trace "$out/profile.json" --commands '0.1:pass;0.7:screenshot:pass.png;0.8:pool;1.6:screenshot:pool.png;1.7:ledge;2.3:screenshot:ledge.png;2.5:falls;3.1:screenshot:falls.png;3.12:dump_render:falls.json;3.2:shoal;3.8:screenshot:shoal.png;3.9:quit' --json
