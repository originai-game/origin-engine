while [ ! -f /tmp/fl/done35 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done36; exec > /tmp/fl/b36.log 2>&1
git checkout -q -f --detach water-stack; (cd /tmp/wl && git diff HEAD) | git apply; python3 /tmp/fl/diagw.py $PWD; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
if grep -q "EXIT 0" /tmp/sh.log; then cp target/release/og /tmp/fl/og-diag; cp target/release/libog_host_node.so /tmp/fl/diag.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh ajit /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/dg-stone.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/ajit /tmp/rtx/ajit.dump /tmp/rtx/ajit.in; fi
git checkout -q -f; echo DONE > /tmp/fl/done36
