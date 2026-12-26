exec > /tmp/fl/b99.log 2>&1; rm -f /tmp/fl/done99
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach water-shore-stage-2; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A12 /tmp/sh.log | head -40; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-sh; cp target/release/libog_host_node.so /tmp/fl/sh.node
pack(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-sh /tmp/fl/sh.node $3 | grep -E "tar.gz|build id|rror" | cut -c1-300; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
pack /tmp/fl/lab-u d5v /tmp/fl/v100.sh; pack /tmp/fl/lab-t d4e /tmp/fl/v101.sh; pack /tmp/fl/lab-l d4h /tmp/fl/v102.sh
df -h / | tail -1; echo DONE > /tmp/fl/done99
