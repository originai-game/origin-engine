#!/bin/bash
# Renders world-study views and writes them to $GPU_JOB_OUTPUT_DIR. Always exits 0; exit codes are in codes.txt.
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
tools=/opt/lab-tools; mkdir -p $tools || { tools=/tmp/lab-tools; mkdir -p $tools; }
if [ ! -x $tools/bun ]; then
  curl -fsSL --retry 3 -o /tmp/dl.tgz https://registry.npmjs.org/@oven/bun-linux-x64/-/bun-linux-x64-1.4.5.tgz &&
  echo "0c72edca57b0cbf0a07a242daf0ea8ea96711827f042b80a1c383ce1cc51c771  /tmp/dl.tgz" | sha256sum -c &&
  tar xzf /tmp/dl.tgz -C /tmp package/bin/bun && install -m755 /tmp/package/bin/bun $tools/bun
fi
date -u; nproc; grep -m1 'model name' /proc/cpuinfo; nvidia-smi
export PATH=$tools:$PATH OG_NATIVE_ADDON=$PWD/addon.node OG_ENGINE_BUILD=$(cat build-id) OG_GFX_BACKEND=vulkan
nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu,power.draw --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
at=$PWD/labs/world
export OG_PRELOADED_PROJECT_JSON="$(sed "s#@ROOT@#$at#g" $at/project.json)" OG_PRELOADED_STRINGS_JSON="$(sed "s#@ROOT@#$at#g" $at/strings.json)"
deadline=$(( $(date +%s) + ${JOB_SECONDS:-600} ))
run() { # name skip commands [args]
  local left=$(( deadline - $(date +%s) )); if [ $left -lt 30 ]; then echo "$1 skipped" >> "$out/codes.txt"; return; fi
  local name=$1 skip=$2 commands=$3; shift 3; mkdir -p "$out/$name"
  echo "== $name $(date -u +%H:%M:%S)"
  OG_SKIP=$skip timeout -k 5 $left bun engine/src/node/run.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size ${SIZE:-1920x1080} --out "$out/$name" --commands "$commands" --json "$@" > "$out/$name.json" 2> "$out/$name.err"
  echo "$name $?" >> "$out/codes.txt"; echo "   end $(date -u +%H:%M:%S)"
}
. ./runs.sh
kill $smi; du -sh "$out"; exit 0
