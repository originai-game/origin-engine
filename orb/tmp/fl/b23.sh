cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done23; exec > /tmp/fl/b23.log 2>&1
git -C /tmp/wl branch -f fin-2 water-draw; git -C /tmp/wl checkout -q fin-2; git -C /tmp/wl cherry-pick water-bed-foam..water-head | tail -1; git -C /tmp/wl checkout -q water-head
git checkout -q -f --detach fin-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; python3 /tmp/fl/diagw.py $PWD
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dg; cp target/release/libog_host_node.so /tmp/fl/dg.node
LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh dg /tmp/fl/og-dg /tmp/fl/dg.node /tmp/fl/dg.sh | tail -2; rm -rf /tmp/rtx/dg
git checkout -q -f; echo DONE > /tmp/fl/done23
