cd /home/user/workspace/repo; . .agents/environment
bash scripts/check.sh > /tmp/check.log 2>&1; echo "EXIT $?" >> /tmp/check.log
