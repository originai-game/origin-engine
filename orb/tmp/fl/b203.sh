exec > /tmp/fl/b203.log 2>&1; rm -f /tmp/fl/done203
cd /home/user/workspace/repo; . .agents/environment
for c in water-hull-press~1 water-hull-press; do git checkout -q -f --detach $c; echo "== $c"
bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders wgsl_rules shader_loops; grep -E '^error|FAILED|panicked|test result|EXIT' -A6 /tmp/sh.log | tail -20; done
bash /tmp/fast.sh cargo test --release -p og-render --lib disturbance; grep -E '^error|FAILED|test result|EXIT' -A6 /tmp/sh.log | tail
bash /tmp/fast.sh cargo clippy --release -p og-env -p og-physics -p og-render -p og-tests --tests; grep -E '^(error|warning)' -A8 /tmp/sh.log | head -40; tail -1 /tmp/sh.log
echo d > /tmp/fl/done203
