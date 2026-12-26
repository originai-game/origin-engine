exec > /tmp/fl/b90.log 2>&1; rm -f /tmp/fl/done90
while [ ! -f /tmp/fl/doneq ]; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment
for v in slots-base slots-new cliff-base cliff-new; do
git checkout -q -f; git checkout -q -f --detach diag-$v; git log --oneline -1; date
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-new && cp target/release/libog_host_node.so /tmp/fl/new.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh $v /tmp/fl/og-new /tmp/fl/new.node /tmp/fl/v90.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/$v.dump /tmp/rtx/$v.in /tmp/rtx/$v
done
git checkout -q -f; git checkout -q -f --detach water-fall-slots
. /tmp/fl/bfn.sh; b water-fall-slots og-render --lib slotsnew
echo DONE > /tmp/fl/done90
