deadline=$(( $(date +%s) + 1000 ))
run still '' "0.1:screenshot:t0.1.png;1.5:screenshot:t1.5.png;5.0:quit"
run banks '' "13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
export OG_DIAG_NOBESIDE=1; run banks0 '' "13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"; unset OG_DIAG_NOBESIDE
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
v=push; timeout 700 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "11.5:quit" --fps 30 --from 2.5 --warmup 20 --first 0 --count 255 2> "$out/$v.err" | bun mux.js $tools/ffmpeg "$out/$v.mp4" 30 > "$out/$v.log" 2>&1; echo "video $v ${PIPESTATUS[0]} $?" >> "$out/codes.txt"
