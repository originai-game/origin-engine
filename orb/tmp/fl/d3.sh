rm -f /tmp/fl/doned; BR=water-long-reach bash /tmp/fl/go.sh cargo test --release -p og-env --lib long_reach; cp /tmp/sh.log /tmp/fl/d3a.log
BR=water-long-reach bash /tmp/fl/go.sh cargo test --release -p og-render --lib water::river; cp /tmp/sh.log /tmp/fl/d3b.log; echo d > /tmp/fl/doned
