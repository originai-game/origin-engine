cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/fl/b13.log 2>&1
git checkout -q -f --detach water-hollow
bash /tmp/fast.sh cargo test --release -p og-env --lib; grep -E "^test |panicked|EXIT|FAILED|test result" -A1 /tmp/sh.log
git checkout -q water-bed-foam -- crates/og-env/src/river/channel.rs; git diff --cached --stat
# the test alone over the old solver
python3 - <<'EOP'
import subprocess
new=subprocess.check_output(['git','show','water-hollow:crates/og-env/src/river/channel.rs'],text=True)
t=new[new.index("/// Beside the river the ground dips"):]
open('crates/og-env/src/river/channel.rs','a').write('\n'+t)
EOP
bash /tmp/fast.sh cargo test --release -p og-env --lib hollow; grep -E "^test |panicked|EXIT" -A1 /tmp/sh.log; git checkout -q -f --detach water-hollow; echo DONE
