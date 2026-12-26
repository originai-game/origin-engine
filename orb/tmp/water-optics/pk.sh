# pk.sh <name>: old, mid (new light, old presets), new, and four (four shadow reads), each drawn and timed in turn
s=/tmp/water-optics/$1; rm -rf $s $s.tar.gz; mkdir $s
for b in waters-old waters-mid waters-new waters-four; do strip -o $s/$b /tmp/water-optics/$b; done
cat > $s/job.sh <<'J'
#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
date -u; nvidia-smi; nvidia-smi --query-gpu=timestamp,name,clocks.sm,clocks.mem,pstate,utilization.gpu --format=csv,noheader -lms 500 > "$out/clocks.csv" & smi=$!
export XDG_RUNTIME_DIR=/tmp; w=$(mktemp -d); ff=/tmp/package/ffmpeg
curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz && echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && chmod +x $ff
L=lake-front,lake-lamps,sea-back,under-lake-front-deep,under-lake-back-deep,under-sea
for k in 1 2; do for b in waters-old waters-four waters-new; do timeout 100 ./$b "$out/time-$b-$k" time $L; echo "time $b $? $(date -u +%T)"; done; done
for b in waters-old waters-mid waters-new waters-four; do
  only=; [ $b = waters-four ] && only=lake-back
  timeout 240 ./$b "$w/$b" auto $only; echo "auto $b $? $(date -u +%T)"; mkdir -p "$out/$b"
  for f in "$w/$b"/*.png; do $ff -v error -y -i "$f" -q:v 2 "$out/$b/$(basename "$f" .png).jpg"; done
done
for b in waters-old waters-new; do
  timeout 120 ./$b "$w/dive-$b" dive; echo "dive $b $? $(date -u +%T)"
  $ff -v error -y -framerate 30 -i "$w/dive-$b/dive%03d.png" -c:v libx264 -crf 17 -pix_fmt yuv420p "$out/dive-$b.mp4"
done
kill $smi; du -sh "$out"; exit 0
J
chmod +x $s/job.sh; tar czf $s.tar.gz -C $s .; ls -la $s.tar.gz
