cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done19; exec > /tmp/fl/b19.log 2>&1
git checkout -q -f --detach fin-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
for t in "-p og-env" "-p og-render water"; do bash /tmp/fast.sh cargo test --release --lib $t; grep -E "FAILED|panicked|^test result|^error|EXIT" /tmp/sh.log; done
cp $(ls -t target/release/build/og-render/*/out/og_render-* | grep -v '\.d$' | head -1) /tmp/fl/bank-fin
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-f2; cp target/release/libog_host_node.so /tmp/fl/f2.node
LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh rf /tmp/fl/og-f2 /tmp/fl/f2.node /tmp/fl/rf.sh | tail -2; rm -rf /tmp/rtx/rf
git checkout -q -f --detach origin/procgen-cliff-crack; git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q; git diff --stat | tail -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-rk; cp target/release/libog_host_node.so /tmp/fl/rk.node
LAB=/tmp/fl/lab-r bash /tmp/rtx/stage2.sh rk3 /tmp/fl/og-rk /tmp/fl/rk.node /tmp/fl/rk.sh | tail -2; rm -rf /tmp/rtx/rk3
git checkout -q -f; echo DONE > /tmp/fl/done19
