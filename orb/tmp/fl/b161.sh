while [ ! -f /tmp/fl/done160 ]; do sleep 1; done
exec > /tmp/fl/b161.log 2>&1; rm -f /tmp/fl/done161
cd /home/user/workspace/repo; . .agents/environment
for v in x1 x2 x3 x4; do git checkout -q -f --detach flk-$v; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-w; cp target/release/libog_host_node.so /tmp/fl/w.node
NOCHECK=--no-check LAB=/tmp/fl/lab-y bash /tmp/rtx/stage2.sh $v /tmp/fl/og-w /tmp/fl/w.node /tmp/fl/v-flk.sh | grep -E "tar.gz|build id" | cut -c1-160; rm -rf /tmp/rtx/$v.dump /tmp/rtx/$v; done; echo d > /tmp/fl/done161
