cd /home/user/workspace/repo; . .agents/environment
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -3 /tmp/sh.log
cp target/release/libog_host_node.so /tmp/w-diag.node; cp target/release/og /tmp/og-diag
bash /tmp/wfd.sh
