exec > /tmp/fl/b43.log 2>&1
while [ ! -e /tmp/fl/done42 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done43
git checkout -q -f --detach water-main; git log --oneline -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-b && cp target/release/libog_host_node.so /tmp/fl/b.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh c-new /tmp/fl/og-b /tmp/fl/b.node /tmp/fl/v43.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/c-new /tmp/rtx/c-new.dump /tmp/rtx/c-new.in
touch /tmp/fl/pk43
bash /tmp/fast.sh cargo test --release -p og-render --lib --test puffs --no-run; grep -E "^error|Executable|EXIT" /tmp/sh.log
cp $(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-lib
cp $(grep -oE 'Executable tests/puffs.rs.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-puffs
bash /tmp/tank/pack.sh tf43 /tmp/fl/job-43.sh /tmp/fl/t-lib /tmp/fl/t-puffs; touch /tmp/fl/pk43t
bash /tmp/chk.sh; tail -3 /tmp/check.log; echo DONE > /tmp/fl/done43
