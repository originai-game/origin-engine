VIEWS='ledge shoal stone'
deadline=$(( $(date +%s) + 900 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const e=(t.traceEvents??t);const m={},n={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of e)if(x.dur>0&&/^main|^gpu frame$|water prepass|prepass/.test(x.name)){(m[x.name]??=[]).push(x.dur/1000);const k=`${x.name}|${x.cat??''}|${x.pid}|${x.tid}`;(n[k]??=[]).push([x.ts,x.dur/1000]);}
const out=Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`);
for(const [k,v] of Object.entries(n)){if(v.length<100)continue;v.sort((a,b)=>a[0]-b[0]);const w=(a,b)=>v.slice(Math.floor(v.length*a),Math.floor(v.length*b)).map(x=>x[1]);const hi=w(.08,.25),lo=w(.6,1);out.push(`TRACK ${k} n${v.length} high ${q(hi,.5)} low ${q(lo,.5)}`);}
fs.writeFileSync(o,out.sort().join('\n')+'\n');
J
for p in 0 2 16; do export OG_PAD=$p; for v in $VIEWS; do run $v-$p '' "0.1:$v;5:screenshot:a.png;15:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-$p.ms"; rm -f "$out/t.trace"; grep -h -m1 OG_PAD "$out/$v-$p.err"; done; done
