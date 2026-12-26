exec > /tmp/fl/b141.log 2>&1; rm -f /tmp/fl/done141 /tmp/fl/donek
bash /tmp/fl/chkb.sh water-sea-edge-2; grep -E "^(PASS|FAIL|SKIPPED|gate F|EXIT)" /tmp/check.log
for a in "-p og-render --lib shore" "-p og-render --test tests shaders" "-p og-env --lib"; do
BR=water-sea-edge-2 bash /tmp/fl/go.sh cargo test --release $a; echo "== $a"; grep -E "^error|FAILED|^test result|EXIT" /tmp/sh.log; done
echo d > /tmp/fl/done141
