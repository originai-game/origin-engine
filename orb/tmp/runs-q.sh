V='0.1:pool;0.9:screenshot:pool.png;1.0:falls;1.6:screenshot:falls.png;1.7:brink;2.2:screenshot:brink.png;2.3:ledge;2.9:screenshot:ledge.png;3.0:falls;3.8:screenshot:falls2.png;3.9:quit'
run falls '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit' --trace "$out/falls-trace.json"
. ./runs-s4.sh
run seq '' "$V"
for k in 1 2; do export OG_DIAG=$k; run v$k '' "$V"; done
export OG_DIAG=3 OG_FLUID_DUMP=$out/dump OG_FLUID_DUMP_EVERY=6; mkdir -p $OG_FLUID_DUMP; run v3 '' "$V"; unset OG_DIAG OG_FLUID_DUMP OG_FLUID_DUMP_EVERY
ls $out/dump | head -3; ls $out/dump | wc -l; ( cd $out/dump && ls | grep -vE -- '-0012[0-9]|-0013[0-9]|-0014[0-4]' | xargs rm -f ); ls -la $out/dump | head -40
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
for v in pool falls ledge; do echo "== video $v $(date -u +%H:%M:%S)"
timeout 240 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "0.1:$v" --fps 30 --from 1.6 --warmup 20 --first 0 --count 120 2> "$out/$v.err" | bun mux.js $tools/ffmpeg "$out/$v.mp4" 30 > "$out/$v.log" 2>&1; echo "video $v ${PIPESTATUS[0]} $?" >> "$out/codes.txt"; done
