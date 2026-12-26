exec > /tmp/fl/b44.log 2>&1
while [ ! -e /tmp/fl/done43 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done44
git status -s | head -5; git log --oneline -1
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; grep -E "^error|Executable|EXIT" /tmp/sh.log
cp $(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-lib
cp $(grep -oE 'Executable tests/.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-it
bash /tmp/tank/pack.sh tf43 /tmp/fl/job-43.sh /tmp/fl/t-lib /tmp/fl/t-it; touch /tmp/fl/pk44t
git checkout -q -f --detach 336087206b
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-b && cp target/release/libog_host_node.so /tmp/fl/b.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh c-336087206b /tmp/fl/og-b /tmp/fl/b.node /tmp/fl/c42.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/c-336087206b /tmp/rtx/c-336087206b.dump /tmp/rtx/c-336087206b.in
git checkout -q -f --detach water-main; echo DONE > /tmp/fl/done44
