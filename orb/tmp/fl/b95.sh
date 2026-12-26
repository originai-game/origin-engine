exec > /tmp/fl/b95.log 2>&1; rm -f /tmp/fl/done95
cd /home/user/workspace/repo; . .agents/environment
bash /tmp/fl/b94.sh d3-pic; cat /tmp/fl/b94.log | cut -c1-300 | grep -E "EXIT|error|build id|tar.gz"; rm -f /tmp/rtx/d3pic.tar.gz
cp /tmp/fl/og-new /tmp/fl/og-pic; cp /tmp/fl/new.node /tmp/fl/pic.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh d3pic /tmp/fl/og-pic /tmp/fl/pic.node /tmp/fl/v95.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/d3pic.dump /tmp/rtx/d3pic
git checkout -q -f; git checkout -q -f --detach water-foam-flow; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-old && cp target/release/libog_host_node.so /tmp/fl/old.node
NOCHECK=--no-check LAB=/tmp/fl/lab-l bash /tmp/rtx/stage2.sh d3old /tmp/fl/og-old /tmp/fl/old.node /tmp/fl/v94.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/d3old.dump /tmp/rtx/d3old
echo DONE > /tmp/fl/done95; df -h / | tail -1
