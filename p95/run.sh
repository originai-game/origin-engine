#!/bin/bash
# run.sh ENGINE_REPO [OUT]: where the slowest frames of the demo town spend
# their time, with 200 residents and 50 cars.
#
# Builds the release package of ENGINE_REPO as it is checked out, cooks the
# town, films nothing: three rounds of 40 s at 1920x1080 and one traced, then
# prints the table. Run again after a break it goes on where it stopped; a
# new commit builds again. OUT defaults to town-p95-out beside this script.
#
# rows.patch makes the engine write each frame's costs. It is applied for the
# build only and taken back out of ENGINE_REPO, whatever happens.
#
# SIZE, SECONDS_EACH, ROUNDS and SCENE (the game's commands) shrink a dry run:
# the whole town drawn in software takes over 15 GB of memory.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ $# -ge 1 ] || { sed -n 2,16p "$0"; exit 2; }
repo=$(cd "$1" && pwd)
out=${2:-$here/town-p95-out}; mkdir -p "$out"; out=$(cd "$out" && pwd)
size=${SIZE:-1920x1080}; secs=${SECONDS_EACH:-40}; rounds=${ROUNDS:-3}
scene=${SCENE:-clock:18.3:0.005;cars:50:0;residents:200:12;player:-29.6:5.4;look:-70:55:125:5:0:-5:50}
export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$HOME/.local/bin:$PATH"
cd "$repo"
sha=$(git rev-parse HEAD); perf=crates/og-runtime/src/author/perf.rs
pkg=$out/pkg; og=$pkg/native/og.linux-x64

if [ "$(cat "$pkg/.built" 2>/dev/null)" != "$sha" ]; then
  echo "== $(date +%T) build $sha"
  # A build that was cut off leaves the patch in.
  if git apply -R --check "$here/rows.patch" 2> /dev/null; then git apply -R "$here/rows.patch"; fi
  git diff --quiet -- $perf || { echo "$repo/$perf has changes: commit or put them away first"; exit 1; }
  git apply "$here/rows.patch"
  trap 'git -C "$repo" checkout -q -- $perf' EXIT
  # What a build leaves in native/ is copied whole: only this one's.
  rm -f packages/engine/native/*.node packages/engine/native/og.linux-x64
  OG_RELEASE=1 sh packages/engine/scripts/build.sh --native > "$out/build.log" 2>&1 || true
  [ -x packages/engine/native/og.linux-x64 ] && ls packages/engine/native/*.node > /dev/null 2>&1 || { tail -30 "$out/build.log"; echo "the build failed: $out/build.log"; exit 1; }
  rm -rf "$pkg"; mkdir -p "$pkg/knowledge"
  cp -rL packages/engine/. "$pkg/"; cp -rL packages/knowledge/. "$pkg/knowledge/"
  # Not this commit's any more.
  rm -rf "$out"/town "$out"/round-* "$out"/trace
  git checkout -q -- $perf; trap - EXIT
  echo "$sha" > "$pkg/.built"
fi

town=$out/town
export OG_ENGINE_PACKAGE=$pkg
# A town whose sources changed since is cooked and measured again.
if [ ! -e "$town/.cooked" ] || [ -n "$(find "$here/town" -newer "$town/.cooked" -print -quit)" ]; then
  echo "== $(date +%T) cook"
  rm -rf "$out"/round-* "$out"/trace
  rm -rf "$town"; cp -r "$here/town" "$town"
  mkdir -p "$town/node_modules/@origingame"; ln -s "$pkg" "$town/node_modules/@origingame/engine"
  (cd "$town" && "$og" cook .) > "$out/cook.log" 2>&1 || { tail -30 "$out/cook.log"; exit 1; }
  touch "$town/.cooked"
fi

cd "$town"
play() { # DIR SECONDS OG_RUN_ARGS...
  local dir=$1 s=$2; shift 2
  [ -e "$dir/.done" ] && return
  echo "== $(date +%T) $(basename "$dir")"
  rm -rf "$dir"; mkdir -p "$dir"
  OG_PERF_ROWS=$dir/rows.csv "$og" run . --no-check --audio null --size "$size" --out "$dir" --headless "$@" \
    --commands "$scene;wait:$s;screenshot:end.png;quit" \
    > "$dir/log.txt" 2>&1 || { tail -30 "$dir/log.txt"; exit 1; }
  touch "$dir/.done"
}
for n in $(seq "$rounds"); do play "$out/round-$n" "$secs" --perf "$out/round-$n"; done
play "$out/trace" "$((secs / 2))" --trace "$out/trace/trace.json"

{ echo "$sha  $size  $(nvidia-smi --query-gpu=name,driver_version --format=csv,noheader 2>/dev/null || echo 'no NVIDIA GPU')  $(sed -n 's/^model name.*: //p' /proc/cpuinfo | head -1)"
  python3 -I "$here/table.py" "$out"; } | tee "$out/table.txt"
echo "ALL DONE"
