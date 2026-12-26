exec > /tmp/fl/b158.log 2>&1; rm -f /tmp/fl/done158
. /tmp/fl/bfn.sh; rm -f
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
git checkout -q -f --detach water-dive; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dv; cp target/release/libog_host_node.so /tmp/fl/dv.node
A="/tmp/fl/og-dv /tmp/fl/dv.node"

ST /tmp/fl/lab-u du-t $A /tmp/fl/v-dive.sh; ST /tmp/fl/lab-s ds-t $A /tmp/fl/v-sink.sh; ST /tmp/fl/lab-a ti-t $A /tmp/fl/v-t2.sh; echo d > /tmp/fl/done158
