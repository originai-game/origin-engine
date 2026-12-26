cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done39 /tmp/fl/pk39*; exec > /tmp/fl/b39.log 2>&1
git checkout -q -f --detach water-stack; git apply /tmp/fl/p38.diff
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
NOCHECK=--no-check LAB=/tmp/fl/lab-w bash /tmp/rtx/stage2.sh bfix /tmp/fl/og-fix /tmp/fl/fix.node /tmp/fl/w-new.sh | grep -E "tar.gz|build id|threw"; rm -rf /tmp/rtx/bfix; touch /tmp/fl/pk39-b
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E "^error|test result|EXIT|FAILED" /tmp/sh.log
cp $(ls -t target/release/build/og-render/*/out/og_render-* | grep -v '\.d$' | head -1) /tmp/fl/bank-fin
bash /tmp/tank/pack.sh tf6 /tmp/fl/job-fin.sh /tmp/fl/bank-fin; touch /tmp/fl/pk39-t
rm -f /tmp/fl/og-main /tmp/fl/main.node /tmp/fl/og-stack /tmp/fl/stack.node; df -h / | tail -1
bash /tmp/chk.sh; tail -3 /tmp/check.log; echo DONE > /tmp/fl/done39
