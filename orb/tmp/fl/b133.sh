exec > /tmp/fl/b133.log 2>&1; rm -f /tmp/fl/done133
while [ ! -e /tmp/fl/donek ]; do sleep 1; done
cp /tmp/check.log /tmp/check-se.log
cd /home/user/workspace/repo; . .agents/environment
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-physics --test buoyancy; grep -E "^error|^test |panicked|EXIT" -A6 /tmp/sh.log | tail -40
EDGE(){ git checkout -q -f --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; (cd /tmp/fl/lab-s && OG_NATIVE_ADDON=$3 OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 900 $2 run . --no-check --headless --seed 5381 --commands "$(cat /tmp/fl/edge.cmd)" --json 2>&1 | grep -o 'EDGE [^"\\]*' > $4; wc -l $4); }
EDGE 8aeb23a425 /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/edge-old
EDGE 9222ed316c /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/edge-new
echo d > /tmp/fl/done133
