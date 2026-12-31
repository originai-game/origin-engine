#!/usr/bin/env bash
# GPU time by pass of four views, each in the realistic and the storybook look.
#
#   bash bench.sh [out directory]        (default: ./bench-out)
#
# Builds the release engine of the checkout it lies in, unless OG names an og
# binary. Needs an NVIDIA card with nothing else on it; takes about 20 minutes
# after the build, most of it the first cook. Prints table.md.
# LOOKS="real story", VIEWS="street eaves tavern hill" and STYLE (fields laid
# over the storybook look, as `RenderSettings: { giRays: 32 }`) narrow a run.
set -u
here=$(cd "$(dirname "$0")" && pwd); scene=$(dirname "$here")
root=$(git -C "$here" rev-parse --show-toplevel 2>/dev/null || dirname "$scene")
out=${1:-$PWD/bench-out}; mkdir -p "$out"; out=$(cd "$out" && pwd)
work=${WORK:-$out/work}; mkdir -p "$work"
if [ -z "${OG:-}" ]; then
  (cd "$root" && export PATH="$HOME/.cargo/bin:$PATH" && sh scripts/gen-api.sh && OG_RELEASE=1 sh packages/engine/scripts/build.sh --native) >"$out/build.log" 2>&1 || { tail -30 "$out/build.log"; exit 1; }
  OG=$(ls "$root"/packages/engine/native/og.linux-x64* | head -1)
fi
unset OG_ENGINE_PACKAGE
export OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/tmp}
for icd in /etc/vulkan/icd.d/nvidia_icd.json /usr/share/vulkan/icd.d/nvidia_icd.json; do
  [ -e $icd ] && export VK_ICD_FILENAMES=$icd VK_DRIVER_FILES=$icd && break
done
street="hour:10:0;from:474:-1:1.7:500:0.4:4.2"
eaves="hour:10:0;from:473:6:12:476:11:7:70"
tavern="hour:15:90;from:0.7:4.1:2:-5:-2.2:1.1:65"
night="hour:21:0;from:0.7:4.1:2:-5:-2.2:1.1:65"
lamps="hour:21:0;from:474:-1:1.7:500:0.4:4.2"
hill="tree:oak:-58:40:0.6:0.9;wind:6;sun:16.2:60;from:-78:31:3.4:22:66:-3"
# Light frames let the card drop its memory clock, which spoils the times: a
# small CUDA context keeps it up.
python3 "$here/hold.py" & hold=$!; trap 'kill $hold 2>/dev/null' EXIT; sleep 2
for look in ${LOOKS:-real story}; do for view in ${VIEWS:-street eaves tavern hill}; do
  case $view in hill) src=hill ;; *) src=town ;; esac; go="${!view};"
  d=$work/$src-$look; mkdir -p "$d"
  rsync -a --exclude .og --exclude bench --exclude perf "$scene/" "$d/"
  sed -i "s#src/main.ts#src/$src.ts#" "$d/project.ts"
  if [ $look = story ]; then
    sed -i 's/defineProject }/defineProject, ref }/; s/seed: 1 }/seed: 1, look: ref("base\/looks\/style") }/' "$d/project.ts"
    [ -n "${STYLE:-}" ] && printf 'import { file } from "@origingame/engine/author";\nexport default file.look({ extends: ["storybook"], %s });\n' "$STYLE" >"$d/content/looks/style.ts"
  else rm -f "$d/content/looks/style.ts"; fi
  (cd "$d" && rm -rf perf og-out && OG_PERF_ROWS=$out/$view-$look.csv timeout 3000 "$OG" run . --headless --size 1920x1080 --perf perf --commands "${go}wait:9;screenshot:view.png;quit") >"$out/$view-$look.log" 2>&1
  echo "$view $look exit $?" >&2
  cp "$d/perf/perf.json" "$out/$view-$look.json"; cp "$d/perf/perf.txt" "$out/$view-$look.txt"; cp "$d"/og-out/*view*.png "$out/$view-$look.png" 2>/dev/null
done; done
nvidia-smi --query-gpu=name,driver_version,clocks.gr,clocks.mem --format=csv,noheader >"$out/card.txt"
python3 "$here/table.py" "$out" | tee "$out/table.md"
