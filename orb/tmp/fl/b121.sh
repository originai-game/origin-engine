exec > /tmp/fl/b118.log 2>&1; rm -f /tmp/fl/done118
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach water-islets; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-diag; cp target/release/libog_host_node.so /tmp/fl/diag.node
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-diag /tmp/fl/diag.node $3 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }

echo d > /tmp/fl/done118
