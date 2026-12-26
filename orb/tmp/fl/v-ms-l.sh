VIEWS='rocks rockslow lip'
deadline=$(( $(date +%s) + 700 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const e=(t.traceEvents??t);const m={};
for(const x of e)if(x.dur>0)(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([k,v])=>v.length>100&&!/^gpu frame \d/.test(k)).map(([k,v])=>{v.sort((a,b)=>a-b);return `${k} n${v.length} p50 ${v[v.length>>1].toFixed(3)} p95 ${v[Math.floor(v.length*.95)].toFixed(3)}`}).sort().join('\n'));
J
for r in 1 2; do for v in $VIEWS; do run $v$r '' "0.1:$v;5:screenshot:a.png;15:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v$r.ms"; rm -f "$out/t.trace"; done; done
