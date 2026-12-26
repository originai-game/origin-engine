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
run fall '' '0.1:flat;1:fall;2.2:screenshot:f0.png;2.4:screenshot:f1.png;2.6:screenshot:f2.png;2.9:screenshot:f3.png;3.3:screenshot:f4.png;4:screenshot:f5.png;4.2:quit'; jpg
for k in boat-swell boat-flat ship-swell dinghy-swell; do SIZE=1280x720 run $k '' "0.1:${k%-*};0.1:${k#*-};5:record:start:$k.mp4:1280x720:30;11:record:stop;11.1:quit"; done
for r in 0 1; do run ms-$r '' "0.1:boat;0.1:swell;8:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/boat-$r.ms"; rm -f "$out/t.trace"; done
for h in ship dinghy; do run $h-flat '' "0.1:$h;0.1:flat;8:screenshot:a.png;10:screenshot:b.png;10.2:quit"; done; jpg
