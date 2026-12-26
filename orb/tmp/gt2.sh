bash /tmp/gt.sh solids_hold solids_meet moving_collider > /tmp/gt-real.log 2>&1
F=crates/og-render/src/systems/fluids/visual_fluid.rs
cd /home/user/workspace/repo; cp $F /tmp/vf.keep
python3 - <<'P'
f='/home/user/workspace/repo/crates/og-render/src/systems/fluids/visual_fluid.rs'
s=open(f).read()
a=".chain(sim.grid.origin.to_array().map(|v| u64::from(v.to_bits())))"
assert a in s
open(f,'w').write(s.replace(a,".chain([0u64])"))
P
bash /tmp/gt.sh solids_hold > /tmp/gt-mut.log 2>&1
cp /tmp/vf.keep $F
echo finished >> /tmp/gt-mut.log
