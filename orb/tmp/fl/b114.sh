while [ ! -f /tmp/fl/done113 ]; do sleep 1; done; rm -f /tmp/fl/done114
[ -f /tmp/fl/foam.node ] && bash /tmp/fl/pack-foam.sh
. /tmp/fl/bfn.sh; rm -f /tmp/fl/wf; b water-foam-patches og-render --lib wf; cp /tmp/sh.log /tmp/fl/wf.log
XDG_RUNTIME_DIR=/tmp OG_RENDERER=software VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json OG_FOAM_DUMP=/tmp/foam3/gpu timeout 600 /tmp/fl/wf a_river_carries --include-ignored --nocapture > /tmp/fl/wf-run.log 2>&1
echo d > /tmp/fl/done114
