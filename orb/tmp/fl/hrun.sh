cd /home/user/workspace/repo && . .agents/environment; cd /tmp/fl/lab-c; rm -f /tmp/fl/hull.log
s=$(date +%s.%N); WDET=$1 WCOL=1 OG_NATIVE_ADDON=/tmp/fl/h.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 400 /tmp/fl/og-h run . --no-check --headless --seed 5381 --commands 0.1:quit --json > /tmp/fl/h.out 2>&1
echo "detail $1: $(echo "$(date +%s.%N) - $s" | bc) s"; grep -oE '"advanceMs":[0-9.]+|"entities":[0-9]+' /tmp/fl/h.out | tr '\n' ' '; grep -oE '"name":"og.physics[a-z.]*","runs"[^}]*|\{[^{}]*"og.physics[^}]*\}' /tmp/fl/h.out | head -4
awk '{n[$1" "$2]++} END{for(i in n)print i,n[i]}' /tmp/fl/hull.log; grep Some /tmp/fl/hull.log | sed 's/.*Some//' | sort | uniq -c | sort -rn | head -4
