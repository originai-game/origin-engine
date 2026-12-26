exec > /tmp/fl/b46.log 2>&1; rm -f /tmp/fl/done46
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach water-main; (cd /tmp/wl && git diff HEAD) | git apply; python3 /tmp/fl/varp.py $PWD; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1

bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-b && cp target/release/libog_host_node.so /tmp/fl/b.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh var46 /tmp/fl/og-b /tmp/fl/b.node /tmp/fl/v46.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/var46 /tmp/rtx/var46.dump /tmp/rtx/var46.in
git checkout -q -f; echo DONE > /tmp/fl/done46
