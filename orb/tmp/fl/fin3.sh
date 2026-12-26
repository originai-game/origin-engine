bash /tmp/fl/chkb.sh water-carry-4; cp /tmp/check.log /tmp/fl/ck-carry4.log
BR=water-carry-4 bash /tmp/fl/go.sh cargo test --release -p og-render-data; cp /tmp/sh.log /tmp/fl/e1.log
BR=water-carry-4 bash /tmp/fl/go.sh cargo test --release -p og-runtime particles; cp /tmp/sh.log /tmp/fl/e3.log
BR=water-carry-4 bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e2.log
echo d > /tmp/fl/donefin
