exec > /tmp/fl/b134.log 2>&1; rm -f /tmp/fl/done134
while [ ! -e /tmp/fl/done133 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
ST /tmp/fl/lab-s0 s0-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-ms-t.sh
git checkout -q -f --detach 8aeb23a425; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
ST /tmp/fl/lab-s0 s0-old /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v-ms-t.sh
echo d > /tmp/fl/done134
bash scripts/clean-targets.sh 2>&1 | tail -4; df -h /home/user | tail -1
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-physics --test tests buoyancy; grep -E "^error|^test |panicked|EXIT" -A6 /tmp/sh.log | tail -40
rm -f /tmp/fl/donek; bash /tmp/fl/chkb.sh water-sea-edge
echo d > /tmp/fl/done134c
