cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done38; exec > /tmp/fl/b38.log 2>&1
git checkout -q -f --detach water-stack; (cd /tmp/wl && git diff HEAD) > /tmp/fl/p38.diff; [ -s /tmp/fl/p38.diff ] && git apply /tmp/fl/p38.diff; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
if grep -q "EXIT 0" /tmp/sh.log; then cp target/release/og /tmp/fl/og-fix; cp target/release/libog_host_node.so /tmp/fl/fix.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh afix /tmp/fl/og-fix /tmp/fl/fix.node /tmp/fl/s38.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/afix /tmp/rtx/afix.dump /tmp/rtx/afix.in; fi
git checkout -q -f; echo DONE > /tmp/fl/done38
