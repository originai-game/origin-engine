deadline=$(( $(date +%s) + 1200 ))
for r in a b; do for v in ledge pool falls; do run $v-$r '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done; done
run brink '' '0.1:brink;1.9:screenshot:brink.png;2.0:quit'
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
for v in brink ledge pool; do echo "== video $v $(date -u +%H:%M:%S)"
timeout 240 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "0.1:$v" --fps 30 --from 1.6 --warmup 20 --first 0 --count 120 2> "$out/$v.err" | bun mux.js $tools/ffmpeg "$out/$v.mp4" 30 > "$out/$v.log" 2>&1; echo "video $v ${PIPESTATUS[0]} $?" >> "$out/codes.txt"; done
