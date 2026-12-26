base=$out
for d in 1 2 3; do
OG_DIAG=$d run t$d '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit' --trace "$out/t$d-trace.json"
OG_DIAG=$d timeout 150 bun engine/src/node/render.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size 1920x1080 --commands "0.1:pool" --fps 30 --from 2.7 --warmup 12 --first 0 --count 4 2> "$out/v$d.err" | bun mux.js $tools/ffmpeg "$out/v$d.mp4" 30 > "$out/v$d.log" 2>&1
done
