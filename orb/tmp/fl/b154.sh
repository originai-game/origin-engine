exec > /tmp/fl/b154.log 2>&1; rm -f /tmp/fl/done154
while [ ! -f /tmp/fl/done153 ]; do sleep 1; done
. /tmp/fl/bfn.sh; rm -f /tmp/fl/dvt
b water-dive og-render "--test tests" dvt; grep -E "^error" -A12 /tmp/sh.log | head -60
/tmp/fl/dvt shaders 2>&1 | grep -E "^test|panicked|result"
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
git checkout -q -f --detach water-dive; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dv; cp target/release/libog_host_node.so /tmp/fl/dv.node
ST /tmp/fl/lab-u du-new2 /tmp/fl/og-dv /tmp/fl/dv.node /tmp/fl/v-dive.sh; ST /tmp/fl/lab-s ds-new2 /tmp/fl/og-dv /tmp/fl/dv.node /tmp/fl/v-sink.sh
strip -o /tmp/rtx/gt/new /tmp/fl/dvt; tar czf /tmp/rtx/gt.tar.gz -C /tmp/rtx/gt .
echo d > /tmp/fl/done154
