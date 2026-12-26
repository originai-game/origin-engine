exec > /tmp/fl/b125.log 2>&1
while [ ! -f /tmp/fl/done124 ]; do sleep 1; done
BR=water-shore-2 bash /tmp/fl/go.sh cargo test --release -p og-render --lib shore; grep -E "^error|^test |panicked|EXIT" -A4 /tmp/sh.log | tail -20
rm -f /tmp/fl/donek; bash /tmp/fl/chkb.sh water-shore-2
echo d > /tmp/fl/done125
