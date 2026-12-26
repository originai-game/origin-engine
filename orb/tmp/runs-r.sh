V='0.1:brink;1.7:pool;2.3:screenshot:pool.png;2.4:falls;3.0:screenshot:falls.png;3.1:brink;3.6:screenshot:brink.png;3.7:ledge;4.3:screenshot:ledge.png;4.4:quit'
use() { export OG_NATIVE_ADDON=$PWD/addon-$1.node OG_ENGINE_BUILD=$(cat build-id-$1); }
use new; run new-shots '' "$V"
use old; run old-shots '' "$V"
for k in 1 2; do for b in old new; do use $b; run $b-time$k '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit' --trace "$out/$b-trace$k.json"; done; done
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
use new
for v in pool falls ledge; do echo "== video $v $(date -u +%H:%M:%S)"
timeout 240 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "0.1:$v" --fps 30 --from 1.6 --warmup 20 --first 0 --count 120 2> "$out/$v.err" | bun mux.js $tools/ffmpeg "$out/$v.mp4" 30 > "$out/$v.log" 2>&1; echo "video $v ${PIPESTATUS[0]} $?" >> "$out/codes.txt"; done
