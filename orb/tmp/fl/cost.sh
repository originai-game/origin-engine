rm -f /tmp/fl/donecost; exec > /tmp/fl/cost.log 2>&1; cd /home/user/workspace/repo; . .agents/environment
for r in "water-long-reach~3" "water-long-reach"; do git checkout -q -f; git checkout -q -f --detach $r; cat /tmp/fl/cost.rs >> crates/og-env/src/river/channel.rs
bash /tmp/fast.sh cargo test --release -p og-env --lib scratch_cost -- --nocapture; grep -E "^error|cells|round|EXIT" -A6 /tmp/sh.log | grep -vE "^test|^$|finished"; done; git checkout -q -f
echo d > /tmp/fl/donecost
