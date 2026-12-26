#!/bin/sh
# The quality bench: five cases under fixed shots, each run alone from a cold
# engine so its load is measured too. Per case: stills after the scene is
# idle, a 4 s recording (1920x1080, 60 fps), og run --json's report (frame
# work, GPU passes, CPU stages, draw calls, GPU memory, the tick
# og.loading.idle first answered true) and the wall time from launch to quit.
#
#   sh tests/fixtures/quality-bench/bench.sh [out-dir]       a hardware GPU
#   SMOKE=1 sh tests/fixtures/quality-bench/bench.sh         no GPU: the
#     simulation and inputs only (OG_RENDERER=none, no stills or video);
#     its frames and timings are unchecked, never results.
#
# Assets first: python3 -I fetch-assets.py . && python3 -I make-frontage.py .
# In a fresh checkout also `bun scripts/assets.ts ensure templates`: the cook
# reads the bundled Chinese face (NotoSansSC) from templates/fonts.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$here/og-out/bench}
case $(uname -s)-$(uname -m) in
  Darwin-arm64) host=darwin-arm64 ;;
  *) host=linux-x64 ;;
esac
og=${OG:-$here/../../../packages/engine/native/og.$host}
# Milliseconds since the epoch; macOS date has no %N.
now() { perl -MTime::HiRes=time -e 'printf "%d", time * 1000'; }
size=1920x1080
mkdir -p "$out"
[ -n "${SMOKE:-}" ] && export OG_RENDERER=none

# name | setup | seconds 2 to 4 | seconds 4 to 6
cases='character|light:day;shot:courier;clip:walk|wait:1;clip:jog;wait:1|wait:1;clip:jump;wait:1
city|light:day;shot:street;clip:walk|wait:2|wait:2
rain|light:rain;shot:street;clip:walk|wait:2|wait:2
interior|light:interior;shot:room;clip:idle|wait:2|wait:2
hud|light:rain;shot:courier;clip:walk|wait:0.1;dump_ui:hud.json;wait:1.9|wait:2'

echo "$cases" | while IFS='|' read -r name setup early late; do
  dir=$out/$name
  rm -rf "$dir"; mkdir -p "$dir"
  # Stills at 2 s (idle well before: facts.idleTick), the clip from 2 s to 6 s.
  if [ -n "${SMOKE:-}" ]; then
    script="$setup;wait:2;expect:state:idle==true;$early;$late;wait:0.1;quit"
  else
    script="$setup;wait:2;screenshot:$name-a.png;record:start:$name.mp4:$size:60;$early;screenshot:$name-b.png;$late;record:stop;wait:0.1;quit"
  fi
  start=$(now)
  (cd "$here" && "$og" run . --headless --no-check --size "$size" --json --out "$dir" --commands "$script") > "$dir/run.jsonl" 2> "$dir/run.err" || echo "$name: og run failed (see $dir/run.err)"
  end=$(now)
  jq -c --arg name "$name" --argjson wallMs $((end - start)) \
    'select(.facts) | {case: $name, ok, renderer, wallMs: $wallMs, advanceMs, idleTick: .facts.idleTick, facts, timings, frames, warnings}' \
    "$dir/run.jsonl" | tee -a "$out/bench.jsonl" | cut -c1-240
done
