cd /home/user/workspace/repo; . .agents/environment
cargo test --release -p og-env --lib river -- --skip scratch > /tmp/acc-river.log 2>&1
cargo test --release -p og-env --lib scratch_cost -- --nocapture > /tmp/acc-cost.log 2>&1
echo TTDONE
