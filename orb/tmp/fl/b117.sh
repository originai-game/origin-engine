exec > /tmp/fl/b117.log 2>&1; rm -f /tmp/fl/done117
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f; git checkout -q -f --detach foam-diag; git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-diag; cp target/release/libog_host_node.so /tmp/fl/diag.node
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-diag /tmp/fl/diag.node $3 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-t film-t /tmp/fl/v-film.sh; p /tmp/fl/lab-k film-k /tmp/fl/v-film-k.sh; p /tmp/fl/lab-s film-s /tmp/fl/v-film-s.sh; p /tmp/fl/lab-a film-a /tmp/fl/v-film-a.sh
echo d > /tmp/fl/done117
