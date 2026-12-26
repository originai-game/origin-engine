while [ ! -f /tmp/fl/done111 ]; do sleep 2; done; rm -f /tmp/fl/done112
. /tmp/fl/bfn.sh; rm -f /tmp/fl/wf; b water-foam-patches og-render --lib wf; cp /tmp/sh.log /tmp/fl/wf.log
export XDG_RUNTIME_DIR=/tmp VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json OG_FOAM_DUMP=/tmp/foam3/gpu
[ -f /tmp/fl/wf ] && timeout 600 /tmp/fl/wf a_river_carries --include-ignored --nocapture > /tmp/fl/wf-run.log 2>&1
BR=water-foam-patches bash /tmp/fl/go.sh cargo test --release -p og-env -p og-runtime --lib -- river shore bank currents fall surf water; cp /tmp/sh.log /tmp/fl/ut2.log
echo d > /tmp/fl/done112
