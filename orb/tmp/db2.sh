cd /home/user/workspace/repo; . .agents/environment; exec >> /tmp/w2.log 2>&1
cp crates/og-env/src/river.rs /tmp/river.keep.rs; python3 -I /tmp/dumpbed.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A5 /tmp/sh.log
cp /tmp/river.keep.rs crates/og-env/src/river.rs
mkdir -p /tmp/fw-dump; rm -f /tmp/fw-dump/*
cp target/release/og /tmp/og-rd; cp target/release/libog_host_node.so /tmp/w-rd.node; echo DVDONE >> /tmp/sh.log
