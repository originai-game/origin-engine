exec > /tmp/fl/b50.log 2>&1; rm -f /tmp/fl/done50
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach water-marks; python3 /tmp/fl/diagw.py $PWD; git log --oneline -1; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-b && cp target/release/libog_host_node.so /tmp/fl/b.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh d50 /tmp/fl/og-b /tmp/fl/b.node /tmp/fl/v50.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/d50 /tmp/rtx/d50.dump /tmp/rtx/d50.in
git checkout -q -f; echo DONE > /tmp/fl/done50
