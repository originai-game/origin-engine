cd /home/user/workspace/repo; . .agents/environment
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E "test result|^error" -A6 /tmp/sh.log
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -2 /tmp/sh.log; cp target/release/libog_host_node.so /tmp/w-fw.node; cp target/release/og /tmp/og-fw
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fw /tmp/og-fw /tmp/w-fw.node /tmp/runs-fallw.sh 2>&1 | tail -2
bash /tmp/rtx/stage2.sh fs /tmp/og-fw /tmp/w-fw.node /tmp/runs-shots.sh 2>&1 | tail -2
echo FW5DONE
