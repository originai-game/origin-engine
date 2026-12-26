cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done2; exec > /tmp/fl/b2.log 2>&1
lib() { bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; tail -3 /tmp/sh.log; cp $(grep Executable /tmp/sh.log | tail -1 | sed 's/.*(\(.*\))/\1/') $1; }
git checkout -q --detach water-bed-foam; lib /tmp/fl/bank-new
git checkout -q water-lamps-3 -- crates/og-render-data; lib /tmp/fl/bank-old; git checkout -q -f --detach water-bed-foam
ONLYX='--example tank' COPY=tank bash /tmp/tank/build.sh water-bed-foam n; tail -2 /tmp/sh.log
ONLYX='--example tank' COPY=tank bash /tmp/tank/build.sh water-lamps-3 o; tail -2 /tmp/sh.log
git status --short; echo DONE > /tmp/fl/done2
