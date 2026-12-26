exec > /tmp/fl/b85.log 2>&1; rm -f /tmp/fl/done85
while [ ! -f /tmp/fl/donef ]; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach water-sparks-2; git log --oneline -1
python3 /tmp/fl/diagw.py $PWD
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-new && cp target/release/libog_host_node.so /tmp/fl/new.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh c85 /tmp/fl/og-new /tmp/fl/new.node /tmp/fl/v71.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/c85.dump /tmp/rtx/c85.in
git checkout -q -f; echo DONE > /tmp/fl/done85
