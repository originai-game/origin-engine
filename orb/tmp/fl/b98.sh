exec > /tmp/fl/b98.log 2>&1; rm -f /tmp/fl/done98
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/rtx/d3pic.tar.gz
git checkout -q -f; git checkout -q -f --detach d3-pic3; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-pic; cp target/release/libog_host_node.so /tmp/fl/pic.node
for n in 8:d4s 9:d4v; do NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh ${n#*:} /tmp/fl/og-pic /tmp/fl/pic.node /tmp/fl/v9${n%%:*}.sh | grep -E "tar.gz|build id" ; rm -rf /tmp/rtx/${n#*:}.dump /tmp/rtx/${n#*:}; done
df -h / | tail -1; echo DONE > /tmp/fl/done98
