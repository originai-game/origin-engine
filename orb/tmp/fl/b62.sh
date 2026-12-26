exec > /tmp/fl/b62.log 2>&1; rm -f /tmp/fl/done62
cd /home/user/workspace/repo; . .agents/environment
one() { git checkout -q -f; git checkout -q -f --detach $1; python3 /tmp/fl/diagw.py $PWD; git log --oneline -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$2 && cp target/release/libog_host_node.so /tmp/fl/$2.node
NOCHECK=--no-check LAB=/tmp/fl/lab-c bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-$2 /tmp/fl/$2.node /tmp/fl/v62.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/$2 /tmp/rtx/$2.dump /tmp/rtx/$2.in; echo PK $2; }
one 06188f2eb9 c62old
one water-solids c62new
git checkout -q -f; echo DONE > /tmp/fl/done62
