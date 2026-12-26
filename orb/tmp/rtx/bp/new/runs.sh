if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
export OG_FFMPEG=$tools/ffmpeg
jpg(){ for p in "$out"/*/*.png; do [ -f "$p" ] && $tools/ffmpeg -loglevel error -y -i "$p" -q:v 2 "${p%.png}.jpg" && rm -f "$p"; done; }
cat > /tmp/tr.js <<'K'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: |gpu frame|water|^frame|buoy|physics/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>60).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
K
SIZE=1280x720 run harbour '' '0.05:show:playing;0.3:key_down:KeyW;11:record:start:harbour.mp4:1280x720:30;19:record:stop;19.1:quit'
for r in 0 1; do run ms-$r '' '0.05:show:playing;0.3:key_down:KeyW;12:quit' --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/harbour-$r.ms"; rm -f "$out/t.trace"; done
tail -c 600 "$out"/harbour.err
