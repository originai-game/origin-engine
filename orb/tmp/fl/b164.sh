exec > /tmp/fl/b164.log 2>&1; rm -f /tmp/fl/done164; while [ ! -f /tmp/fl/done163 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment
B(){ git checkout -q -f --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log; cp target/release/og /tmp/fl/og-w; cp target/release/libog_host_node.so /tmp/fl/w.node; }
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-w /tmp/fl/w.node $3 | grep -E "tar.gz|build id" | cut -c1-160; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
B water-foam-film; ST /tmp/fl/lab-s fs6 /tmp/fl/v-film.sh; ST /tmp/fl/lab-a w6 /tmp/fl/v-bub.sh; echo d > /tmp/fl/done164
