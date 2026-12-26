exec > /tmp/fl/b150.log 2>&1; rm -f /tmp/fl/done150 /tmp/fl/done150p
. /tmp/fl/bfn.sh
b water-dive og-render --lib dvu; [ -f /tmp/fl/dvu ] || grep -E "^error" -A9 /tmp/sh.log | head -60; /tmp/fl/dvu water:: 2>&1 | grep -E "FAILED|panicked|test result|lens"
b water-dive og-render "--test volumetric" dvt; [ -f /tmp/fl/dvt ] || grep -E "^error" -A9 /tmp/sh.log | head -60
export XDG_RUNTIME_DIR=/tmp VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json
OG_RENDERER=software timeout 600 /tmp/fl/dvt a_l --include-ignored --test-threads 1 2>&1 | tail -20
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
git checkout -q -f --detach water-dive; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dv; cp target/release/libog_host_node.so /tmp/fl/dv.node
ST /tmp/fl/lab-u du-new /tmp/fl/og-dv /tmp/fl/dv.node /tmp/fl/v-dive.sh; ST /tmp/fl/lab-s ds-new /tmp/fl/og-dv /tmp/fl/dv.node /tmp/fl/v-sink.sh
git checkout -q -f --detach tpad-new; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
ST /tmp/fl/lab-u du-old /tmp/fl/og-pnew /tmp/fl/pnew.node /tmp/fl/v-dive.sh; ST /tmp/fl/lab-s ds-old /tmp/fl/og-pnew /tmp/fl/pnew.node /tmp/fl/v-sink.sh
echo d > /tmp/fl/done150
