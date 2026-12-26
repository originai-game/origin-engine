while [ ! -f /tmp/fl/done150 ]; do sleep 2; done
exec > /tmp/fl/b151.log 2>&1; rm -f /tmp/fl/done151
. /tmp/fl/bfn.sh; export XDG_RUNTIME_DIR=/tmp VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json
b water-dive og-render "--test tests" dvt; grep -E "^error" -A9 /tmp/sh.log | head -40
cd /home/user/workspace/repo; . .agents/environment
OG_RENDERER=software timeout 900 /tmp/fl/dvt volumetric --include-ignored --test-threads 1 2>&1 | tail -25
# the same test over the old shaders
git -C /tmp/wl branch -f dive-oldfog water-sea-edge-2; cd /tmp/wl; git worktree add -q /tmp/wo dive-oldfog; cp crates/og-render/tests/volumetric.rs /tmp/wo/crates/og-render/tests/; git -C /tmp/wo commit -qam wip; git worktree remove --force /tmp/wo
b dive-oldfog og-render "--test tests" dvo; cd /home/user/workspace/repo; OG_RENDERER=software timeout 900 /tmp/fl/dvo once --include-ignored --test-threads 1 2>&1 | tail -12
echo d > /tmp/fl/done151
