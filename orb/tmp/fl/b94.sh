exec > /tmp/fl/b94.log 2>&1; rm -f /tmp/fl/done94
cd /home/user/workspace/repo; . .agents/environment
one(){ git checkout -q -f; git checkout -q -f --detach $1; git log --oneline -1; date
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$2 && cp target/release/libog_host_node.so /tmp/fl/$2.node
NOCHECK=--no-check LAB=/tmp/fl/lab-l bash /tmp/rtx/stage2.sh d3$2 /tmp/fl/og-$2 /tmp/fl/$2.node /tmp/fl/v94.sh; rm -rf /tmp/rtx/d3$2.dump /tmp/rtx/d3$2.in; }
one ${1:-water-long-reach} new
echo DONE > /tmp/fl/done94
