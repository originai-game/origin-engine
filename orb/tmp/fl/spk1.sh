rm -f /tmp/fl/dones2
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render-data --test particles; cp /tmp/sh.log /tmp/fl/s-cpu.log
echo d>/tmp/fl/dones2
