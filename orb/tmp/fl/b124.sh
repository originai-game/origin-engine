exec > /tmp/fl/b124.log 2>&1; rm -f /tmp/fl/done124
cd /home/user/workspace/repo; . .agents/environment
BR=water-shore-2 bash /tmp/fl/go.sh cargo test --release -p og-render --lib shore; grep -E "^error|test |panicked|EXIT" -A6 /tmp/sh.log | tail -40
git log --oneline -1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-diag; cp target/release/libog_host_node.so /tmp/fl/diag.node
NOCHECK=--no-check LAB=/tmp/fl/lab-s bash /tmp/rtx/stage2.sh film-s2 /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v-film-s.sh | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/film-s2.dump /tmp/rtx/film-s2
(cd packages/engine && OG_BIN=/tmp/fl/og-diag OG_NATIVE_ADDON=/tmp/fl/diag.node timeout 300 bun test tests/basin.test.ts 2>&1 | tail -30 | cut -c1-200)
echo d > /tmp/fl/done124
