# final water-shore: GPU test binary, then og + addon (generated API), then basin.test.ts
. /tmp/fl/bfn.sh; b water-shore og-render --lib w8; echo d > /tmp/fl/doneg
cd /home/user/workspace/repo; . .agents/environment; git log --oneline -1 > /tmp/fl/b110.log
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?" >> /tmp/fl/b110.log
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log >> /tmp/fl/b110.log
cp target/release/og /tmp/fl/og-sh; cp target/release/libog_host_node.so /tmp/fl/sh.node
(cd packages/engine && OG_BIN=/tmp/fl/og-sh OG_NATIVE_ADDON=/tmp/fl/sh.node timeout 300 bun test tests/basin.test.ts 2>&1 | tail -30 | cut -c1-200) >> /tmp/fl/b110.log
echo d > /tmp/fl/done110
