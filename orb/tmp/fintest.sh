cd /home/user/workspace/repo; . .agents/environment
cargo test --no-fail-fast -p og-render -p og-env -p og-worldgen > /tmp/cpu-p0.log 2>&1
sed -i '469s/false/true/' crates/og-render/src/renderer/config.rs
bash /tmp/gt.sh plunge_transfers solids moving_collider > /tmp/gt-p0.log 2>&1
sed -i '469s/true/false/' crates/og-render/src/renderer/config.rs
git diff --stat; echo done
