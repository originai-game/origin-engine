deadline=$(( $(date +%s) + 700 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const e=(t.traceEvents??t);const m={};
for(const x of e)if(x.dur>0&&/water|visual sim|^gpu frame|river|physics|^tick/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).map(([k,v])=>{v.sort((a,b)=>a-b);return `${k} n${v.length} p50 ${v[v.length>>1].toFixed(3)} p95 ${v[Math.floor(v.length*.95)].toFixed(3)}`}).sort().join('\n'));
J
for v in falls brink ledge pool shoal stone; do run s-$v '' "0.1:$v;5:screenshot:$v-a.png;5.5:screenshot:$v-b.png;12:screenshot:$v-c.png;12.1:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"; done
