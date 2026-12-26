rm -f /tmp/fl/done123; . /tmp/fl/bfn.sh; rm -f /tmp/fl/w8; b water-shore-2 og-render --lib w8; bash /tmp/tank/pack.sh wt10 /tmp/fl/job-w8.sh /tmp/fl/w8
BR=water-shore-2 bash /tmp/fl/go.sh cargo test --release -p og-env -p og-physics -p og-runtime --lib -- shore waves ocean sea water surf river bank; cp /tmp/sh.log /tmp/fl/ut3.log
echo d > /tmp/fl/done123
