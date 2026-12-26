while ! grep -q P5DONE /tmp/p5.log; do sleep 2; done
cd /home/user/workspace/repo; cp crates/og-env/src/river/channel.rs /tmp/keep.chan.rs; python3 -I /tmp/diagflow.py; : > /tmp/df.log
for m in full held none; do DF_MODE=$m bash /tmp/fast.sh cargo test --release -p og-env --lib -- diag_flow --nocapture; grep -E 'FLOWDIAG|^error|panicked' -A3 /tmp/sh.log | grep -v '^--' >> /tmp/df.log; done
cp /tmp/keep.chan.rs crates/og-env/src/river/channel.rs; echo DFDONE >> /tmp/df.log
