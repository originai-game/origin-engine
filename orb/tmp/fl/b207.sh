exec > /tmp/fl/b207.log 2>&1; rm -f /tmp/fl/done207
cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach water-crests
bash /tmp/fast.sh cargo test --release -p og-render --test tests --no-run; tail -5 /tmp/sh.log
bash /tmp/fast.sh cargo clippy --release -p og-render --tests; grep -E '^(error|warning)' -A8 /tmp/sh.log | head -40; tail -1 /tmp/sh.log
echo d > /tmp/fl/done207
