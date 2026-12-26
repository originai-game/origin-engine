cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done16; exec > /tmp/fl/b16.log 2>&1
git checkout -q -f --detach water-head && OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E "^test |test result|EXIT" /tmp/sh.log | grep -v "ok$"
git checkout -q -f --detach origin/procgen-cliff-crack
git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q; git diff --stat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-rk; cp target/release/libog_host_node.so /tmp/fl/rk.node
LAB=/tmp/fl/lab-r bash /tmp/rtx/stage2.sh rk2 /tmp/fl/og-rk /tmp/fl/rk.node /tmp/fl/rk.sh | tail -3; rm -rf /tmp/rtx/rk2
git checkout -q -f; git status --short; echo DONE > /tmp/fl/done16
