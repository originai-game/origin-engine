rm -f /tmp/fl/donev; BR=water-dry bash /tmp/fl/go.sh cargo test --release -p og-env --lib does_not_jump; cp /tmp/sh.log /tmp/shore-new.log
cd /home/user/workspace/repo; . .agents/environment; python3 - <<'P'
import subprocess
f='crates/og-env/src/river/channel.rs'
new=open(f).read(); old=subprocess.check_output(['git','show','a9c580a4d1:'+f],text=True)
open(f,'w').write(old+"\n"+new[new.index("/// As a river drains off the bars"):])
P
cargo test --release -p og-env --lib does_not_jump > /tmp/shore-old.log 2>&1; git checkout -q -f; echo d > /tmp/fl/donev
