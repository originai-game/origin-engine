exec > /tmp/fl/mut.log 2>&1; rm -f /tmp/fl/donemut
cd /home/user/workspace/repo; . .agents/environment
t(){ echo "== $1"; git diff --stat | tail -1; bash /tmp/fast.sh cargo test --release -p $2 --lib $3; grep -E "^test .*(ok|FAILED)$|^error" /tmp/sh.log; git checkout -q -f; }
git checkout -q -f; git checkout -q -f --detach water-long-reach-2
sed -i 's/const SPARE: usize = 2048;/const SPARE: usize = 0;/; s/ && stray != f32::MAX.to_bits()//' crates/og-env/src/river/mesh.rs; t "old cells" og-env long_reach
python3 - <<'P'
import re
p='crates/og-render/src/systems/water/river.rs'; s=open(p).read()
s=s.replace("        thin(river, &mut reaches);\n","",1).replace(".min(STEP);",".min(STEP).max(river.length() as f32 / 4000.0);",1); open(p,'w').write(s)
P
t "old rows" og-render long_river
python3 - <<'P'
p='crates/og-runtime/src/bind/water.rs'; s=open(p).read()
s=s.replace("river.end_at(level);","let _ = level;",1); open(p,'w').write(s)
P
t "old mouth" og-runtime a_tributary
echo d > /tmp/fl/donemut
