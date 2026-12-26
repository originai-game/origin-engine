cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done28
git checkout -q -f --detach fin-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib water; cp /tmp/sh.log /tmp/fl/t28.log
cp $(ls -t target/release/build/og-render/*/out/og_render-* | grep -v '\.d$' | head -1) /tmp/fl/bank-fin
bash /tmp/tank/pack.sh tf3 /tmp/fl/job-fin.sh /tmp/fl/bank-fin
git checkout -q -f --detach water-head; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/chk.sh; echo DONE > /tmp/fl/done28
