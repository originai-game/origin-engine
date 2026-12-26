while ! grep -q FW3DONE /tmp/fw3.log; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment
git switch -q --detach origin/main
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -2 /tmp/sh.log; cp target/release/og /tmp/og-am; cp target/release/libog_host_node.so /tmp/w-am.node
bash /tmp/rtx/stage2.sh am /tmp/og-am /tmp/w-am.node /tmp/runs-bc.sh 2>&1 | tail -2; git switch -q water-falls-budget; echo AMDONE
