exec > /tmp/fl/b155.log 2>&1; rm -f /tmp/fl/done155
. /tmp/fl/bfn.sh; rm -f /tmp/fl/dvt /tmp/fl/dvo
b side-old og-render "--test tests" dvo; b water-dive og-render "--test tests" dvt; grep -E "^error" -A12 /tmp/sh.log | head -40
strip -o /tmp/rtx/gt/old /tmp/fl/dvo; strip -o /tmp/rtx/gt/new /tmp/fl/dvt; sed -i 's#^./old .*#./old higher_than --include-ignored --test-threads 1#' /tmp/rtx/gt/job.sh; tar czf /tmp/rtx/gt.tar.gz -C /tmp/rtx/gt .
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
git checkout -q -f --detach water-dive; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dv; cp target/release/libog_host_node.so /tmp/fl/dv.node
A="/tmp/fl/og-dv /tmp/fl/dv.node"
ST /tmp/fl/lab-u du-s $A /tmp/fl/v-dive.sh; ST /tmp/fl/lab-s ds-s $A /tmp/fl/v-sink.sh; ST /tmp/fl/lab-y by-s $A /tmp/fl/v-bay.sh
df -h /tmp | tail -1; echo d > /tmp/fl/done155
