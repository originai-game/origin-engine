rm -f /tmp/fl/done113
. /tmp/fl/bfn.sh; rm -f /tmp/fl/wf; b water-foam-patches og-render --lib wf; cp /tmp/sh.log /tmp/fl/wf.log
export XDG_RUNTIME_DIR=/tmp OG_RENDERER=software VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json OG_FOAM_DUMP=/tmp/foam3/gpu
[ -f /tmp/fl/wf ] && timeout 600 /tmp/fl/wf a_river_carries --include-ignored --nocapture > /tmp/fl/wf-run.log 2>&1
unset OG_RENDERER
cd /home/user/workspace/repo; . .agents/environment; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30 > /tmp/fl/foam-err.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-foam; cp target/release/libog_host_node.so /tmp/fl/foam.node
echo d > /tmp/fl/done113
