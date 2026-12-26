exec > /tmp/fl/b70.log 2>&1; rm -f /tmp/fl/done70
cd /home/user/workspace/repo; . .agents/environment
for k in base new; do
C=water-thin-walls; [ $k = base ] && C=e36f5ec7df
git checkout -q -f; git checkout -q -f --detach $C; git log --oneline -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$k && cp target/release/libog_host_node.so /tmp/fl/$k.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh c70$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/v70.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/c70$k.dump /tmp/rtx/c70$k.in; echo "PK $k"
done
bash /tmp/fast.sh cargo test --release -p og-env --lib; grep -E "^test result|FAILED|EXIT" /tmp/sh.log
bash /tmp/chk.sh; tail -3 /tmp/check.log; echo DONE > /tmp/fl/done70
