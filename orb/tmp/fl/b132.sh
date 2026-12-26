exec > /tmp/fl/b132.log 2>&1; rm -f /tmp/fl/done132
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
RE(){ d=$(mktemp -d); tar xzf /tmp/rtx/$1.tar.gz -C $d; cp $3 $d/runs.sh; tar czf /tmp/rtx/$2.tar.gz -C $d .; rm -rf $d; }
EDGE(){ (cd /tmp/fl/lab-s && OG_NATIVE_ADDON=$2 OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 600 $1 run . --no-check --headless --seed 5381 --commands "$(cat /tmp/fl/edge.cmd)" --json 2>&1 | grep -o 'EDGE [^"\\]*' > $3; wc -l $3); }
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-env -p og-render --lib shore; grep -E "^error|^test |panicked|EXIT" -A8 /tmp/sh.log | tail -60
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-render --test tests shaders; grep -E "^error|^test |panicked|EXIT" -A8 /tmp/sh.log | tail -30
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-se; cp target/release/libog_host_node.so /tmp/fl/se.node
ST /tmp/fl/lab-s se-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-swash.sh
RE se-new sv-new /tmp/fl/v-swash2.sh; RE se-new sf-new /tmp/fl/v-film-s.sh; RE se-new sm-new /tmp/fl/v-ms-t.sh
ST /tmp/fl/lab-k ke-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v-film-k.sh
ST /tmp/fl/lab-a ae-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v98b.sh
EDGE /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/edge-new
echo d > /tmp/fl/done132
