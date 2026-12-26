cd /home/user/workspace/repo; . .agents/environment
git checkout -q --detach water-fluid-air; bash scripts/check.sh > /tmp/check-air.log 2>&1; echo "EXIT $?" >> /tmp/check-air.log
bash /tmp/fast.sh cargo test --release -p og-render --lib -- water fluid; grep "test result" /tmp/sh.log >> /tmp/check-air.log
git switch -q water-falls-edge; echo AIRDONE >> /tmp/check-air.log
