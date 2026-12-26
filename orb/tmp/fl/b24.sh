cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done24; exec > /tmp/fl/b24.log 2>&1
git checkout -q -f --detach origin/procgen-cliff-crack; git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; python3 /tmp/fl/diagw.py $PWD
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dg; cp target/release/libog_host_node.so /tmp/fl/dg.node
LAB=/tmp/fl/lab-r bash /tmp/rtx/stage2.sh dr /tmp/fl/og-dg /tmp/fl/dg.node /tmp/fl/dg.sh | tail -2; rm -rf /tmp/rtx/dr
git checkout -q -f; echo DONE > /tmp/fl/done24
