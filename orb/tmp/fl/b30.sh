cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done30
git checkout -q -f --detach water-head
(cd /tmp/wl && git diff) > /tmp/fl/p.diff; git apply /tmp/fl/p.diff
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib water::river; cp /tmp/sh.log /tmp/fl/t30.log
# the same test over the old rules
python3 - <<'P'
import re
p='crates/og-render/src/systems/water/river.rs'; new=open(p).read()
import subprocess
old=subprocess.check_output(['git','show','water-head:'+p],text=True)
i=new.index('/// Water that lies on over a bank'); j=new.index("/// The river's deepest mid-stream")
open(p,'w').write(old.replace("/// The river's deepest mid-stream",new[i:j]+"/// The river's deepest mid-stream",1))
P
bash /tmp/fast.sh cargo test --release -p og-render --lib water_over_a_low_bank; cp /tmp/sh.log /tmp/fl/t30o.log
git checkout -q -f; echo DONE > /tmp/fl/done30
RDS=/tmp/rd-r/0.txt bash /tmp/fl/b18.sh water-head diff
