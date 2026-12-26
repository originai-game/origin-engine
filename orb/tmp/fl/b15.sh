cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done15; exec > /tmp/fl/b15.log 2>&1
git -C /tmp/wl checkout -q fin && git -C /tmp/wl reset -q --hard water-draw && git -C /tmp/wl cherry-pick water-bed-foam..water-head | tail -1
git checkout -q -f --detach fin; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; tail -1 /tmp/sh.log; cp $(grep Executable /tmp/sh.log | tail -1 | sed 's/.*(\(.*\))/\1/') /tmp/fl/bank-fin
echo DONE > /tmp/fl/done15
