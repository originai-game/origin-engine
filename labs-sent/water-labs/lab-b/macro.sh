#!/bin/sh
set -eu
export OG_GFX_BACKEND=vulkan
out=${1:-og-out/macro}
mkdir -p "$out"
"${OG_BIN:-og}" run . --headless --size 1920x1080 --out "$out" --commands '0.05:flower;0.25:screenshot:flower.png;0.3:leaf;0.5:screenshot:leaf.png;0.55:pebbles;0.75:screenshot:pebbles.png;0.8:quit' --json
