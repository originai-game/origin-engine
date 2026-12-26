exec > /tmp/fl/b60.log 2>&1; rm -f /tmp/fl/done60
cd /home/user/workspace/repo; . .agents/environment; df -h /tmp | tail -1
one() { # <branch> <og name> 
git checkout -q -f; git checkout -q -f --detach $1; python3 /tmp/fl/diagw.py $PWD; git log --oneline -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$2 && cp target/release/libog_host_node.so /tmp/fl/$2.node
NOCHECK=--no-check LAB=/tmp/fl/lab-c bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-$2 /tmp/fl/$2.node /tmp/fl/v60.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2.in; }
one water-marks c60old
one water-solids c60new
git checkout -q -f; git checkout -q -f --detach water-solids
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; grep -E "^error|Executable|EXIT" /tmp/sh.log
cp $(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-lib
cp $(grep -oE 'Executable tests/.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-it
bash /tmp/tank/pack.sh tf60 /tmp/fl/job-60.sh /tmp/fl/t-lib /tmp/fl/t-it
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/chk.sh; tail -5 /tmp/check.log; echo DONE > /tmp/fl/done60
