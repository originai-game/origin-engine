cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach fin-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
cat /tmp/fl/scratch_head.rs >> crates/og-render/src/systems/water/river.rs
bash /tmp/fast.sh cargo test --release -p og-render --lib scratch_ribbon -- --nocapture; cp /tmp/sh.log /tmp/fl/head.log; git checkout -q -- crates; echo DONE >> /tmp/fl/head.log
