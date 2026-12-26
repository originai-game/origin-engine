cd /home/user/workspace/repo; . .agents/environment
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json XDG_RUNTIME_DIR=/tmp OG_GFX_BACKEND=vulkan
cargo test -q -j 16 -p og-render --lib -- --ignored --nocapture "$@" 2>&1 | tail -60
