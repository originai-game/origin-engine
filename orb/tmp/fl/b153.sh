exec > /tmp/fl/b153.log 2>&1; rm -f /tmp/fl/done153 /tmp/fl/donek
bash /tmp/fl/chkb.sh water-dive; grep -E "^(PASS|FAIL|SKIPPED|gate|EXIT)" /tmp/check.log
for c in water-dive~2 water-dive~1; do BR=$c bash /tmp/fl/go.sh cargo test --release -p og-render --test tests shaders; echo "== $c"; grep -E "^error|FAILED|^test result|EXIT" /tmp/sh.log; done
BR=water-dive bash /tmp/fl/go.sh cargo test --release -p og-render --lib water; grep -E "^error|FAILED|^test result|EXIT" /tmp/sh.log
echo d > /tmp/fl/done153
