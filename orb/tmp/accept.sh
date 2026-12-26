cd /home/user/workspace/repo; . .agents/environment
mv crates/og-env/examples /tmp/ex-keep 2>/dev/null
cargo test --release -p og-env --lib river > /tmp/acc-river.log 2>&1
for t in scratch_still scratch_angles scratch_cost scratch_world; do cargo test --release -p og-env --lib $t -- --nocapture --test-threads 1 > /tmp/acc-$t.log 2>&1; done
cargo test --release -p og-render --lib river > /tmp/acc-render.log 2>&1
echo ACCDONE
