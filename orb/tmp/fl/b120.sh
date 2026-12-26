exec > /tmp/fl/b120.log 2>&1; rm -f /tmp/fl/done120
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach water-islets; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-isl; cp target/release/libog_host_node.so /tmp/fl/isl.node
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-isl /tmp/fl/isl.node $3 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-s isl /tmp/fl/v-film-s.sh
echo d > /tmp/fl/done120
