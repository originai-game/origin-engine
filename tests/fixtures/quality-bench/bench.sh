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

# name | setup at tick 0 | the case's own steps
cases='character|light:day;shot:courier;clip:walk|3:clip:jog;5:clip:jump
city|light:day;shot:street;clip:walk|
rain|light:rain;shot:street;clip:walk|
interior|light:interior;shot:room;clip:idle|
hud|light:rain;shot:courier;clip:walk|2.1:dump_ui:hud.json'

echo "$cases" | while IFS='|' read -r name setup steps; do
  dir=$out/$name
  rm -rf "$dir"; mkdir -p "$dir"
  pre=$(echo "$setup" | tr ';' '\n' | sed 's/^/0:/' | paste -sd ';' -)
  # Stills at 2 s (idle well before: facts.idleTick), the clip from 2 s to 6 s.
  if [ -n "${SMOKE:-}" ]; then
    shots="2:expect:state:idle==true"
  else
    shots="2:screenshot:$name-a.png;4:screenshot:$name-b.png;2:record:start:$name.mp4:$size:60;6:record:stop"
  fi
  # og run takes steps in ascending time: a stable sort keeps same-time steps in order.
  script=$(echo "$pre;$shots${steps:+;$steps};6.1:quit" | tr ';' '\n' | sort -s -t: -k1,1g | paste -sd ';' -)
  start=$(now)
  (cd "$here" && "$og" run . --headless --no-check --size "$size" --json --out "$dir" --commands "$script") > "$dir/run.jsonl" 2> "$dir/run.err" || echo "$name: og run failed (see $dir/run.err)"
  end=$(now)
  jq -c --arg name "$name" --argjson wallMs $((end - start)) \
    'select(.facts) | {case: $name, ok, renderer, wallMs: $wallMs, advanceMs, idleTick: .facts.idleTick, facts, timings, frames, warnings}' \
    "$dir/run.jsonl" | tee -a "$out/bench.jsonl" | cut -c1-240
done
