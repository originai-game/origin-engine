cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done37; exec > /tmp/fl/b37.log 2>&1
git checkout -q -f --detach water-stack; (cd /tmp/wl && git diff HEAD) | git apply; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib water; grep -E "^error|test result|EXIT|FAILED" /tmp/sh.log
cp $(ls -t target/release/build/og-render/*/out/og_render-* | grep -v '\.d$' | head -1) /tmp/fl/bank-fin
bash /tmp/tank/pack.sh tf5 /tmp/fl/job-fin.sh /tmp/fl/bank-fin; echo DONE > /tmp/fl/done37
