exec > /tmp/fl/b96.log 2>&1; rm -f /tmp/fl/done96
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/rtx/d3new.tar.gz /tmp/rtx/d3old.tar.gz
pack(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-$3 /tmp/fl/$3.node $4 | grep -E "tar.gz|build id|rror" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
build(){ git checkout -q -f; git checkout -q -f --detach $1; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log; cp target/release/og /tmp/fl/og-$2 && cp target/release/libog_host_node.so /tmp/fl/$2.node; }
build water-long-reach-2 fin; pack /tmp/fl/lab-l d3l fin /tmp/fl/v97.sh; pack /tmp/fallw d3fn fin /tmp/fl/v96.sh
build origin/main main; pack /tmp/fl/lab-l d3m main /tmp/fl/v97.sh; pack /tmp/fallw d3fm main /tmp/fl/v96.sh
df -h / | tail -1; echo DONE > /tmp/fl/done96
