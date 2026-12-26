exec > /tmp/fl/b200.log 2>&1; rm -f /tmp/fl/done200
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach water-hull-press
bash /tmp/fast.sh cargo test --release -p og-physics --test tests buoyancy; grep -E '^error|^test |FAILED|panicked|EXIT' -A6 /tmp/sh.log | tail -60
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E '^error|FAILED|panicked|test result|EXIT|disturb' -A8 /tmp/sh.log | tail -60
echo d > /tmp/fl/done200
