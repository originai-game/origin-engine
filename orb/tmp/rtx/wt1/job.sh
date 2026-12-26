#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
date -u; nvidia-smi; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
export XDG_RUNTIME_DIR=/tmp; w=$(mktemp -d); ff=/tmp/package/ffmpeg
curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz && echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && chmod +x $ff
for b in waters-l1 waters-l2 waters-l3; do timeout 300 ./$b "$w/$b" shot level-,crest-,under-coastal,under-lake-front-deep,under-lake-back-deep,shadowed; echo "shot $b $? $(date -u +%T)"; mkdir -p "$out/$b"
  for f in "$w/$b"/*.png; do $ff -v error -y -i "$f" -q:v 2 "$out/$b/$(basename "$f" .png).jpg"; done; done
for k in 1 2; do for b in waters-l1 waters-l2 waters-l3; do timeout 200 ./$b "$out/time-$b-$k" time shadowed-0,shadowed-2,shadowed-4,shadowed-8,level-coastal,level-lake,crest-lake; echo "time $b $? $(date -u +%T)"; done; done
kill $smi; export XDG_RUNTIME_DIR=/tmp
timeout 300 ./tests water_light --include-ignored; echo "exit light $?"; timeout 300 ./tests fluid_over_water --include-ignored; echo "exit over $?"
timeout 400 ./bank water --include-ignored; echo "exit water $?"; timeout 300 ./bank volumetric --include-ignored; echo "exit vol $?"
exit 0
