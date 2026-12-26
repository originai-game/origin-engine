cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/check-light.log
git checkout -q --detach water-light-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash scripts/check.sh > /tmp/check-light.log 2>&1; echo "EXIT $?" >> /tmp/check-light.log
bash /tmp/fast.sh cargo test --release -p og-render --lib -- water fluid; grep "test result" /tmp/sh.log >> /tmp/check-light.log
git switch -q water-falls-edge; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo LIGHTDONE2 >> /tmp/check-light.log
