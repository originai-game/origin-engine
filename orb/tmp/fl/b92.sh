exec > /tmp/fl/b92.log 2>&1; rm -f /tmp/fl/done92
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach d01; git log --oneline -1; date
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-new && cp target/release/libog_host_node.so /tmp/fl/new.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh d01b /tmp/fl/og-new /tmp/fl/new.node /tmp/fl/v92.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/d01b.dump /tmp/rtx/d01b.in /tmp/rtx/d01b
echo DONE > /tmp/fl/done92
