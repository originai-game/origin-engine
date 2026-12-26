cd /home/user/workspace/repo; . .agents/environment; git checkout -q --detach water-lamps-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; cp /tmp/sh.log /tmp/sh.test
bash /tmp/ship20.sh
bash /tmp/chk.sh
