deadline=$(( $(date +%s) + 1500 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: water$|gpu frame|water|probe-light|^frame/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J
for r in 0 1; do for v in bridge crest corner inland up; do
  run $v-$r '' "0.1:$v;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-$r.ms"; rm -f "$out/t.trace"
done; done
