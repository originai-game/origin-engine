#!/bin/sh
set -eu
export OG_GFX_BACKEND=vulkan
out=${1:-og-out/study}
mkdir -p "$out"
"${OG_BIN:-og}" run . --headless --size 1920x1080 --out "$out" --trace "$out/profile.json" --commands '0.5:screenshot:continuous.png;0.51:dump_render:continuous.json;0.6:graphic;1.1:screenshot:bands.png;1.11:dump_render:bands.json;1.2:detail;1.7:screenshot:detail.png;1.71:dump_render:detail.json;1.8:pass;2.4:screenshot:pass.png;2.41:dump_render:pass.json;2.5:falls;3.1:screenshot:falls.png;3.11:dump_render:falls.json;3.2:mill;3.8:screenshot:mill.png;3.81:dump_render:mill.json;3.9:fleece;4.5:screenshot:fleece.png;4.51:dump_render:fleece.json;4.6:quit' --json
