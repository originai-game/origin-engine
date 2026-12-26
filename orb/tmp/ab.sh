cd /home/user/workspace/repo; . .agents/environment
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json XDG_RUNTIME_DIR=/tmp OG_GFX_BACKEND=vulkan
C=crates/og-render/src/renderer/config.rs
sed -i '469s/false/true/' $C
mkdir -p /tmp/abn /tmp/abo
DUMP_DIR=/tmp/abn cargo test -q -j 16 -p og-render --test tests -- --ignored --nocapture --test-threads 1 fluid_over_water > /tmp/ab-new.log 2>&1
git apply -R /tmp/copy.patch
DUMP_DIR=/tmp/abo cargo test -q -j 16 -p og-render --test tests -- --ignored --nocapture --test-threads 1 fluid_over_water > /tmp/ab-old.log 2>&1
git apply /tmp/copy.patch
sed -i '469s/true/false/' $C
git status --short; tail -5 /tmp/ab-new.log; tail -5 /tmp/ab-old.log; echo ABDONE
