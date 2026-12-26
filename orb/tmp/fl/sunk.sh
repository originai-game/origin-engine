while [ ! -f /tmp/fl/donep ] || [ ! -f /tmp/fl/done70 ]; do sleep 1; done; rm -f /tmp/fl/dones
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render-data --test particles; cp /tmp/sh.log /tmp/sunk-new.log
cd /home/user/workspace/repo; . .agents/environment; git checkout -q water-debris -- crates/og-render-data/src/particles/cpu.rs
cargo test --release -p og-render-data --test particles stay_on_ground > /tmp/sunk-old.log 2>&1; git checkout -q -f; echo d > /tmp/fl/dones
