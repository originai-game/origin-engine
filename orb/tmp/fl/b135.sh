exec > /tmp/fl/b135.log 2>&1; rm -f /tmp/fl/done135
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
RE(){ d=$(mktemp -d); tar xzf /tmp/rtx/$1.tar.gz -C $d; cp $3 $d/runs.sh; tar czf /tmp/rtx/$2.tar.gz -C $d .; rm -rf $d; }
git checkout -q -f --detach se-time; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-se; cp target/release/libog_host_node.so /tmp/fl/se.node
ST /tmp/fl/lab-s sm-fin /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-ms-t.sh
RE sm-fin sf-fin /tmp/fl/v-film-s.sh
echo d > /tmp/fl/done135
