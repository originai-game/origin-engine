exec > /tmp/fl/b119.log 2>&1; rm -f /tmp/fl/done119
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach water-shore-2; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-s2; cp target/release/libog_host_node.so /tmp/fl/s2.node
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-s2 /tmp/fl/s2.node $3 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-a sbase /tmp/fl/v98.sh; p /tmp/fl/lab-f45 gbase /tmp/fl/v-f.sh
echo d > /tmp/fl/done119
