deadline=$(( $(date +%s) + 420 ))
cat > /tmp/occ.js <<'J'
const fs=require('fs'),out=process.argv[2];let o='';
for(const f of fs.readdirSync(out+'/dump').filter(f=>f.endsWith('.bin')).sort()){
 const d=fs.readFileSync(out+'/dump/'+f);const u=new Uint32Array(d.buffer.slice(d.byteOffset,d.byteOffset+d.length));const fl=new Float32Array(u.buffer);
 const [a,b,c]=u;const n=u[3],p0=3+a,st=b/n;let live=0,pool=0,last=-1;const w=new Set,g=new Set;
 for(let i=0;i<n;i++){const v=fl[p0+i*st+3];if(v!==0){live++;if(v<0)pool++;last=i;w.add(i>>5);g.add(i>>6)}}
 let fly=0;for(let i=0;i<c/12;i++)if(fl[p0+b+i*12+3]>0)fly++;
 o+=`${f} n ${n} live ${live} pool ${pool} last ${last} warps ${w.size} groups ${g.size} spray ${fly} of ${c/12} dims ${u[7]},${u[8]},${u[9]} sub ${u[3+57]}\n`}
fs.writeFileSync(out+'/occ.txt',o);
J
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const e=(t.traceEvents??t);
fs.writeFileSync(o,JSON.stringify(e.filter(x=>x.name==='visual simulation'||/^gpu frame/.test(x.name)).map(x=>[x.name,x.tid,x.ts,x.dur,x.args])));
J
export OG_FLUID_DUMP=$out/dump OG_FLUID_DUMP_EVERY=60; mkdir -p $OG_FLUID_DUMP
run dump '' "0.1:falls;15:quit"; unset OG_FLUID_DUMP; bun /tmp/occ.js "$out"; rm -rf "$out/dump"
for r in 1 2; do run t$r '' "0.1:falls;15:screenshot:falls.png;15.1:quit" --trace "$out/t$r.trace"; bun /tmp/tr.js "$out/t$r.trace" "$out/t$r.gpu"; rm -f "$out/t$r.trace"; done
