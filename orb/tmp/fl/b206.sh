exec > /tmp/fl/b206.log 2>&1; rm -f /tmp/fl/done206
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach water-crests
bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders wgsl_rules shader_loops; grep -E '^error|FAILED|panicked|test result|EXIT' -A6 /tmp/sh.log | tail -20
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E '^error|FAILED|panicked|test result|EXIT' -A6 /tmp/sh.log | tail
bash /tmp/fast.sh cargo clippy --release -p og-render -p og-render-data --tests; grep -E '^(error|warning)' -A8 /tmp/sh.log | head -40; tail -1 /tmp/sh.log
echo d > /tmp/fl/done206
