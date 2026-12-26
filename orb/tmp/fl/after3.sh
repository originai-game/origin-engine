while [ ! -e /tmp/fl/doneq2 ]; do sleep 3; done
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-render-data; cp /tmp/sh.log /tmp/fl/e1.log
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e2.log
BR=water-fall-slots bash /tmp/fl/go.sh cargo test --release -p og-render --lib visual_fluid; cp /tmp/sh.log /tmp/fl/e4.log
echo d > /tmp/fl/doneq3
