rm -f /tmp/fl/done7; exec > /tmp/fl/b7.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cd /home/user/workspace/repo; cp target/release/og /tmp/fl/og-foam; cp target/release/libog_host_node.so /tmp/fl/foam.node
bash /tmp/chk.sh; tail -3 /tmp/check.log; echo DONE > /tmp/fl/done7
