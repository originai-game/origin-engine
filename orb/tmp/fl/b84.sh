cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done84
for b in water-thin-walls-2 e36f5ec7df; do git checkout -q -f --detach $b; cat /tmp/fl/still.rs >> crates/og-env/src/river/channel.rs
bash /tmp/fast.sh cargo test --release -p og-env --lib scratch_still -- --nocapture; cp /tmp/sh.log /tmp/fl/still-$b.log; done
git checkout -q -f; echo d > /tmp/fl/done84
