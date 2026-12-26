deadline=$(( $(date +%s) + 700 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&/^main|gpu frame|fluid|prepass/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J
for v in pool falls stone shoal; do run $v '' "0.1:$v;5:screenshot:a.png;6:screenshot:b.png;7:screenshot:c.png;12:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"; done
