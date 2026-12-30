#!/usr/bin/env bash
# What a surface drawn by a distance function (`shape_at`) costs: the GPU time
# a frame of an empty court, then with slime, smooth lava and rocky lava before
# it, each one's box half of a 1920x1080 screen, shadows included.
#
#   scripts/bench-shapes.sh [ROUNDS] [FRAMES]   default 5 rounds of 300 frames
#
# The scenes take turns, so a card that warms up slows all alike. Prints the
# median and the 95th percentile of all frames, and the median over the empty
# court's; the frames' own times stay in the directory it names.
set -eu -o pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.bun/bin:$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
rounds=${1:-5} frames=${2:-300}
icd=/usr/share/vulkan/icd.d/nvidia_icd.json
[ -f "$icd" ] && export VK_ICD_FILENAMES=$icd
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/tmp}
bun scripts/assets.ts ensure crates/og-tests >&2
[ -f crates/og-records/src/generated/records.rs ] || sh scripts/gen-api.sh >&2
cargo build -q -p og-tests --bin og-gfx >&2
gfx=${CARGO_TARGET_DIR:-target}/debug/og-gfx
out=$(mktemp -d /tmp/bench-shapes.XXXXXX)
export OG_GFX_BACKEND=vulkan OG_GFX_SIZE=1920x1080 OG_GFX_SERIAL=1 OG_GFX_CLOCK=1 OG_SHAPE_FILL=50
one() { # name, count, kind
  OG_SHAPE_N=$2 OG_SHAPE_KIND=$3 OG_GFX_FRAME_TIMES=$out/$1.txt \
    "$gfx" fx-shape-cost --frames "$frames" > "$out/$1.log" 2>&1 || { cat "$out/$1.log" >&2; exit 1; }
}
for r in $(seq "$rounds"); do
  echo "round $r of $rounds" >&2
  one empty 0 0
  one slime 1 0
  one lava-smooth 1 1
  one lava-rock 1 4
done
grep -oE 'adapter="[^"]*"' "$out/empty.log"
at() { sort -n "$out/$1.txt" | awk -v q="$2" '{ v[NR] = $1 } END { i = int(q * NR + 0.999999); print v[i < 1 ? 1 : i] }'; }
base=$(at empty 0.5)
printf '%-12s %8s %10s %10s %14s\n' scene frames 'median ms' 'p95 ms' 'over empty ms'
for s in empty slime lava-smooth lava-rock; do
  m=$(at $s 0.5)
  printf '%-12s %8d %10.2f %10.2f %14.2f\n' "$s" "$(wc -l < "$out/$s.txt")" "$m" "$(at $s 0.95)" "$(awk "BEGIN { print $m - $base }")"
done
echo "frame times: $out"
