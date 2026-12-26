cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/donelv; git checkout -q -f --detach water-sparks-2
cat /tmp/fl/lv.rs >> crates/og-env/src/river.rs
bash /tmp/fast.sh cargo test --release -p og-env --lib scratch_levels -- --nocapture; cp /tmp/sh.log /tmp/fl/lv.log; git checkout -q -f; echo d>/tmp/fl/donelv
