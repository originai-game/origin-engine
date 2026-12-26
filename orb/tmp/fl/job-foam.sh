#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; w=$(mktemp -d); ff=/tmp/package/ffmpeg
date -u; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
for b in old new; do timeout 200 ./bank-$b water_turns_white --include-ignored; echo "exit $b $?"; done
timeout 400 ./bank-new fluid --include-ignored; echo "exit fluid $?"
[ -x $ff ] || { curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz && echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && chmod +x $ff; }
v() { b=$1 n=$2; shift 2; date -u +%T; env W=1280 H=720 SHOT=2 SUNX=-0.5 SUNY=0.6 SUNZ=0.5 CELL=0.2 SUB=2 VISC=1 BULK=false "$@" timeout 400 ./tank-$b "$w/$n" > "$out/$n.log" 2>&1; echo "$n $?"
  $ff -v error -y -framerate 30 -pattern_type glob -i "$w/$n/f*.png" -c:v libx264 -crf 17 -pix_fmt yuv420p "$out/$n.mp4"; rm -r "$w/$n"; }
for b in o n; do
v $b wave-$b VIEW=4 AT=27 WIDE=6 SLOPE=0.08333 WAVE=1.2 TICKS=620 FROM=400
v $b waveside-$b VIEW=3 AT=27 WIDE=6 SLOPE=0.08333 WAVE=1.2 TICKS=620 FROM=400
v $b dam-$b VIEW=2 AT=7 DAM=3 WIDE=4 CELL=0.12 FLAT=16 DEPTH=0.5 SLOPE=0.5 WAVE=0.2 SETTLE=100000 TICKS=300 FROM=2
done
kill $smi; du -sh "$out"; exit 0
