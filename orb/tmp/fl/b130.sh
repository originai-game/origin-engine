exec > /tmp/fl/b130.log 2>&1; rm -f /tmp/fl/done130
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
EDGE(){ (cd /tmp/fl/lab-s && OG_NATIVE_ADDON=$2 OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 600 $1 run . --no-check --headless --seed 5381 --commands "$(cat /tmp/fl/edge.cmd)" --json 2>&1 | grep -o 'EDGE [^"\\]*' > $3; wc -l $3); }
git checkout -q -f --detach 8aeb23a425; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
ST /tmp/fl/lab-s se-old /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v-swash.sh
ST /tmp/fl/lab-k ke-old /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v-film-k.sh
EDGE /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/edge-old
git checkout -q -f --detach water-sea-edge; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; git status --short | head
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-se; cp target/release/libog_host_node.so /tmp/fl/se.node
ST /tmp/fl/lab-s se-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-swash.sh
ST /tmp/fl/lab-k ke-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-film-k.sh
EDGE /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/edge-new
(cd packages/engine && OG_BIN=/tmp/fl/og-se OG_NATIVE_ADDON=/tmp/fl/se.node timeout 400 bun test tests/basin.test.ts 2>&1 | tail -12 | cut -c1-200)
echo d > /tmp/fl/done130
