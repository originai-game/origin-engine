deadline=$(( $(date +%s) + 1000 ))
SIZE=3840x2160 run still4k '' "4.0:quit"
SIZE=3840x2160 run banks4k '' "15.7:quit"
run still '' "0.1:screenshot:t0.1.png;3.0:screenshot:t3.png;4.0:quit"
run banks '' "7.5:screenshot:a2.png;11.5:screenshot:a3.png;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
v=push; timeout 700 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "12.9:quit" --fps 30 --from 2.5 --warmup 20 --first 0 --count 309 2> "$out/$v.err" | bun mux.js $tools/ffmpeg "$out/$v.mp4" 30 > "$out/$v.log" 2>&1; echo "video $v ${PIPESTATUS[0]} $?" >> "$out/codes.txt"
