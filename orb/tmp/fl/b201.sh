exec > /tmp/fl/b201.log 2>&1; rm -f /tmp/fl/done201
while [ ! -f /tmp/fl/done200 ]; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment
eval "$(grep -E '^(B|ST)\(\)' /tmp/fl/b175.sh)"
B water-hull-press; ST /tmp/fl/lab-h h-new /tmp/fl/v-h.sh; tail -30 /tmp/gen.log
bash /tmp/fast.sh cargo test --release -p og-physics --test tests buoyancy; grep -E '^error|^test |FAILED|panicked|EXIT' -A6 /tmp/sh.log | tail -30
B origin/land-thirty-two; ST /tmp/fl/lab-h h-old /tmp/fl/v-h.sh
echo d > /tmp/fl/done201
