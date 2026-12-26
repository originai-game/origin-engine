cat > /tmp/tr.js <<'K'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: |gpu frame|water|^frame/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>60).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
K
S=''; for t in 6 7 8 9 10 11; do S="$S;$t:screenshot:s$t.png"; done
for h in dinghy boat ship; do for s in flat swell; do run $h-$s '' "0.1:$h;0.1:$s$S;11.2:quit"; done; done
run fall '' '0.1:flat;1:fall;2.2:screenshot:f0.png;2.4:screenshot:f1.png;2.6:screenshot:f2.png;2.9:screenshot:f3.png;3.3:screenshot:f4.png;4:screenshot:f5.png;4.2:quit'
for r in 0 1; do for h in boat; do run ms-$h-$r '' "0.1:$h;0.1:swell;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$h-$r.ms"; rm -f "$out/t.trace"; done; done
