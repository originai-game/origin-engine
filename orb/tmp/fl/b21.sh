cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done21; : > /tmp/fl/probe.log
for old in 0 1; do git checkout -q -f --detach water-head; OLD=$old python3 - <<'P'
import os
f='crates/og-env/src/river/channel.rs'; s=open(f).read()
if os.environ['OLD']=='1': s=s.replace("let most = if self.grid.is_wall(i) {","let most = if false && self.grid.is_wall(i) {")
s=s.replace("        for x in [2.8, 3.02, 4., 4.98] {\n","        for x in [3.02, 4.] { for z in [0.62, 0.7, 0.8, 0.9, 1.0, 1.2, 1.5] { let w = river.at(Vec2::new(x, z)); eprintln!(\"P {rock} {x} {z} {:?}\", w.map(|w| (w.level, w.depth, w.dry, w.slope))); } }\n        for x in [2.8, 3.02, 4., 4.98] {\n",1)
open(f,'w').write(s)
P
bash /tmp/fast.sh cargo test --release -p og-env --lib water_beside_a_dry_rock -- --nocapture; echo OLD=$old >> /tmp/fl/probe.log; grep "^P \|^test\|^error" /tmp/sh.log >> /tmp/fl/probe.log; done
git checkout -q -f; echo DONE > /tmp/fl/done21
