. /home/user/workspace/repo/.agents/environment
cd /home/user/workspace/repo
git show HEAD:crates/og-render/src/systems/water/river.rs > crates/og-render/src/systems/water/river.rs
sed 's/let mut sweep = sweep/let sweep = sweep/; s/ribbon(&r, &mut sweep)/ribbon(\&r, \&sweep)/' /tmp/scratch_ribbon.rs >> crates/og-render/src/systems/water/river.rs
OUT=/tmp/rib-old.txt cargo test --release -p og-render --lib scratch_ribbon -- --nocapture > /tmp/rib-old.log 2>&1
cat /tmp/river.step.rs /tmp/scratch_ribbon.rs > crates/og-render/src/systems/water/river.rs
cd /tmp/river-main; git checkout -q -- crates/og-render
sed 's/let mut sweep = sweep/let sweep = sweep/; s/ribbon(&r, &mut sweep)/ribbon(\&r, \&sweep)/; /flow: None/d' /tmp/scratch_ribbon.rs >> crates/og-render/src/systems/water/river.rs
OUT=/tmp/rib-main.txt cargo test --release -p og-render --lib scratch_ribbon -- --nocapture > /tmp/rib-main.log 2>&1
echo RIBDONE
