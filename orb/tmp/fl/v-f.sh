deadline=$(( $(date +%s) + 700 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const e=(t.traceEvents??t);const m={};
for(const x of e)if(x.dur>0)(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([k,v])=>v.length>100&&!/^gpu frame \d/.test(k)).map(([k,v])=>{v.sort((a,b)=>a-b);return `${k} n${v.length} p50 ${v[v.length>>1].toFixed(3)} p95 ${v[Math.floor(v.length*.95)].toFixed(3)}`}).sort().join('\n'));
J

for r in 1 2; do run near$r '' "0.1:near;8:screenshot:a.png;8.5:screenshot:b.png;14:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/near$r.ms"; rm -f "$out/t.trace"; done
run above '' "0.1:above;8:screenshot:a.png;8.5:screenshot:b.png;8.6:quit"
run low '' "0.05:low;0.1:near;8:screenshot:a.png;8.5:screenshot:b.png;8.6:far;12:screenshot:c.png;12.1:quit"
