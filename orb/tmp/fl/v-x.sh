cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: |gpu frame|water|particle|^frame/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>60).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J
run img '' '0.1:vlake;2:screenshot:lake0.png;2.1:flake;2.18:screenshot:lake1.png;2.4:screenshot:lake2.png;2.7:screenshot:lake3.png;3.3:screenshot:lake4.png;5:vriver;7:screenshot:river0.png;7.1:friver;7.3:screenshot:river1.png;7.6:screenshot:river2.png;8.2:screenshot:river3.png;10:vsea;12:screenshot:sea0.png;12.1:fsea;12.5:screenshot:sea1.png;12.9:screenshot:sea2.png;13.3:screenshot:sea3.png;14:fdry;14.6:quit'
for r in 0 1; do for v in lake river sea; do
  run $v-calm-$r '' "0.1:v$v;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-calm-$r.ms"; rm -f "$out/t.trace"
  run $v-stir-$r '' "0.1:v$v;0.2:l$v;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-stir-$r.ms"; rm -f "$out/t.trace"
done; done
