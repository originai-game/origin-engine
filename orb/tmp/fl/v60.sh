deadline=$(( $(date +%s) + 1700 ))
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
s() { local n=$1; shift; for v in "$@"; do run $n-$v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done; }
vid() { local d=$1; mkdir -p "$out/k-$d"
( [ $d = film ] && export WDIAG=film; run v-$d '' "0.1:stone;4.6000:screenshot:v000.png;4.6333:screenshot:v001.png;4.6667:screenshot:v002.png;4.7000:screenshot:v003.png;4.7333:screenshot:v004.png;4.7667:screenshot:v005.png;4.8000:screenshot:v006.png;4.8333:screenshot:v007.png;4.8667:screenshot:v008.png;4.9000:screenshot:v009.png;4.9333:screenshot:v010.png;4.9667:screenshot:v011.png;5.0000:screenshot:v012.png;5.0333:screenshot:v013.png;5.0667:screenshot:v014.png;5.1000:screenshot:v015.png;5.1333:screenshot:v016.png;5.1667:screenshot:v017.png;5.2000:screenshot:v018.png;5.2333:screenshot:v019.png;5.2667:screenshot:v020.png;5.3000:screenshot:v021.png;5.3333:screenshot:v022.png;5.3667:screenshot:v023.png;5.4000:screenshot:v024.png;5.4333:screenshot:v025.png;5.4667:screenshot:v026.png;5.5000:screenshot:v027.png;5.5333:screenshot:v028.png;5.5667:screenshot:v029.png;5.6000:screenshot:v030.png;5.6333:screenshot:v031.png;5.6667:screenshot:v032.png;5.7000:screenshot:v033.png;5.7333:screenshot:v034.png;5.7667:screenshot:v035.png;5.8000:screenshot:v036.png;5.8333:screenshot:v037.png;5.8667:screenshot:v038.png;5.9000:screenshot:v039.png;5.9333:screenshot:v040.png;5.9667:screenshot:v041.png;6.0000:screenshot:v042.png;6.0333:screenshot:v043.png;6.0667:screenshot:v044.png;6.1000:screenshot:v045.png;6.1333:screenshot:v046.png;6.1667:screenshot:v047.png;6.2000:screenshot:v048.png;6.2333:screenshot:v049.png;6.2667:screenshot:v050.png;6.3000:screenshot:v051.png;6.3333:screenshot:v052.png;6.3667:screenshot:v053.png;6.4000:screenshot:v054.png;6.4333:screenshot:v055.png;6.4667:screenshot:v056.png;6.5000:screenshot:v057.png;6.5333:screenshot:v058.png;6.5667:screenshot:v059.png;6.65:quit" )
$tools/ffmpeg -loglevel error -y -framerate 30 -i "$out/v-$d/v%03d.png" -c:v libx264 -crf 14 -preset medium -pix_fmt yuv420p -movflags +faststart "$out/$d.mp4"
for k in 00 10 20 30 40 50; do cp "$out/v-$d/v0$k.png" "$out/k-$d/"; done; rm -rf "$out/v-$d"; }
( export WCOL=1; s col pool falls brink )
s t1 pool falls brink stone shoal
vid film; vid seen
s t2 pool falls brink stone shoal
