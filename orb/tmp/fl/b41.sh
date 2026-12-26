cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done41; exec > /tmp/fl/b41.log 2>&1
git checkout -q -f --detach water-stack; git log --oneline -1; python3 /tmp/fl/varw.py $PWD; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|warning: unused" -A6 /tmp/sh.log | head -40; tail -1 /tmp/sh.log
if grep -q "EXIT 0" /tmp/sh.log; then cp target/release/og /tmp/fl/og-var; cp target/release/libog_host_node.so /tmp/fl/var.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh var41 /tmp/fl/og-var /tmp/fl/var.node /tmp/fl/v41.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/var41 /tmp/rtx/var41.dump /tmp/rtx/var41.in; fi
git checkout -q -f; echo DONE > /tmp/fl/done41
