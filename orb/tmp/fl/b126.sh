exec > /tmp/fl/b126.log 2>&1; rm -f /tmp/fl/done126
cd /home/user/workspace/repo; . .agents/environment
BR=foam-diag2 bash /tmp/fl/go.sh cargo test --release -p og-render --lib -- foam shader --include-ignored; grep -E "^error|^test |panicked|EXIT|laid|kept" -A5 /tmp/sh.log | tail -60
echo t > /tmp/fl/done126t
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-fd; cp target/release/libog_host_node.so /tmp/fl/fd.node
echo d > /tmp/fl/done126
