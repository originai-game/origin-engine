cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done26
git checkout -q -f --detach water-head; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib water; cp /tmp/sh.log /tmp/fl/t26.log
bash /tmp/chk.sh; echo DONE > /tmp/fl/done26
