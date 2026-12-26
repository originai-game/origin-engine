cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const ev=(t.traceEvents??t).filter(x=>x.dur>0&&!/flight/.test(x.name));
for(const x of ev)(m[x.name+' /'+(x.tid??'')+'/'+(x.cat??'')]??=[]).push(x.dur/1000);
const frames=Math.max(1,...Object.entries(m).filter(([k])=>k.startsWith('main: water')).map(([,v])=>v.length));
fs.writeFileSync(o,`frames ${frames}\n`+Object.entries(m).map(([k,v])=>[k,v.length,v.reduce((a,b)=>a+b,0)/frames]).filter(x=>x[2]>0.004).sort((a,b)=>b[2]-a[2]).map(([k,n,s])=>`${s.toFixed(3)} ms/frame n${n} ${k}`).join('\n')+'\n');
J
run img '' '0.1:vsea;2:screenshot:sea0.png;2.1:fsea;2.18:screenshot:sea1.png;2.45:screenshot:sea2.png;2.8:screenshot:sea3.png;3.4:screenshot:sea4.png;6:fdash;6.6:screenshot:dash1.png;7.0:screenshot:dash2.png;7.4:screenshot:dash3.png;8:quit'
for r in 0 1; do for v in lake river sea; do
  run $v-calm-$r '' "0.1:v$v;7:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-calm-$r.ms"; rm -f "$out/t.trace"
  run $v-stir-$r '' "0.1:v$v;0.2:l$v;7:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-stir-$r.ms"; rm -f "$out/t.trace"
done; done
