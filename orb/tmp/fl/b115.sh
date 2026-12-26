rm -f /tmp/fl/done115; . /tmp/fl/bfn.sh; rm -f /tmp/fl/wm; b foam-mean og-render --lib wm
export XDG_RUNTIME_DIR=/tmp OG_RENDERER=software VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json
printf '%s\n=>\n%s\n' "const FOAM_PATCH_SHARE: f32 = 0.9;" "const FOAM_PATCH_SHARE: f32 = 0.0;" > /tmp/fl/share0
timeout 600 /tmp/fl/wm scratch_mean --include-ignored --nocapture > /tmp/fl/wm-1.log 2>&1
OG_SUB=/tmp/fl/share0 timeout 600 /tmp/fl/wm scratch_mean --include-ignored --nocapture > /tmp/fl/wm-0.log 2>&1
echo d > /tmp/fl/done115
