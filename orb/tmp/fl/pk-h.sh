rm -f /tmp/fl/doneh /tmp/fl/e1.log /tmp/fl/e2.log /tmp/fl/e3.log
BR=water-carry-2 bash /tmp/fl/go.sh cargo test --release -p og-render-data; cp /tmp/sh.log /tmp/fl/e1.log
grep -q "EXIT 0" /tmp/fl/e1.log && { BR=water-carry-2 bash /tmp/fl/go.sh cargo test --release -p og-runtime particles; cp /tmp/sh.log /tmp/fl/e3.log;  BR=water-carry-2 bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e2.log; }
echo d>/tmp/fl/doneh
