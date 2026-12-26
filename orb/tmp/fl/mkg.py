ff=open('/tmp/fl/v-dive.sh').read();ff=ff[ff.index('if [ ! -x'):ff.index('keep=$out')]
tr='''cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&!/flight/.test(x.name)&&/^main: water$|gpu frame|water|probe-light|^frame/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\\n')+'\\n');
J
'''
def timing(views): return tr+f'''for r in 0 1; do for v in {views}; do
  run $v-$r '' "0.1:$v;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v-$r.ms"; rm -f "$out/t.trace"
done; done
'''
D='deadline=$(( $(date +%s) + 1500 ))\n'
def clip(name,tag,pre=''):
    c=pre+f'0.1:{tag}0;'
    for k in range(120): c+=f'{4+k/30:.4f}:{tag}{k};{4+k/30+1/60:.4f}:screenshot:v{k:03d}.png;'
    return f'''keep=$out; out=/tmp/vframes; rm -rf $out; mkdir -p $out
run {name} '' '{c}8.3:quit'
cat $out/codes.txt >> $keep/codes.txt; cp $out/{name}.err $keep/
$tools/ffmpeg -loglevel error -y -framerate 30 -i "$out/{name}/v%03d.png" -c:v libx264 -crf 13 -preset medium -pix_fmt yuv420p -movflags +faststart "$keep/{name}.mp4"
rm -rf $out; out=$keep
'''
still=lambda name,pre,vs: f"run {name} '' '"+pre+''.join(f'{0.1+3*i:.1f}:{v};{2.9+3*i:.1f}:screenshot:{v}.png;' for i,v in enumerate(vs))+f"{3*len(vs)+0.2:.1f}:quit'\n"
g=D+ff+still('day','',['bridge','pier','cave','wall','hull','crest'])+still('night','0.05:night;',['bridge','hull','wall','cave'])
for n in ('mh','mp','mc','mv'): g+=clip(n,n)
g+=clip('mhn','mh','0.05:night;')
g+=timing('bridge crest corner inland up').replace('for r in 0 1','for r in 0')
open('/tmp/fl/v-g.sh','w').write(g)
open('/tmp/fl/v-ts.sh','w').write(D+timing('h30 shore low h300'))
open('/tmp/fl/v-ta.sh','w').write(D+timing('stone shoal pool falls'))
open('/tmp/fl/v-gt.sh','w').write(D+timing('bridge crest corner inland up'))
