deadline=$(( $(date +%s) + 1500 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: water$|gpu frame|water|probe-light|^frame/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J
for r in 0 1 2; do for v in h30 shore low h300; do
  run $v-$r '' "0.1:$v;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-$r.ms"; rm -f "$out/t.trace"
done; done
run img '' '0.1:h30;2.9:screenshot:h30.png;3.1:shore;5.9:screenshot:shore.png;6.1:low;8.9:screenshot:low.png;9.1:h300;11.9:screenshot:h300.png;12.2:quit'
