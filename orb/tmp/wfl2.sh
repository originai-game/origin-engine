cd /home/user/workspace/repo; . .agents/environment
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; tail -2 /tmp/gen.log
bash /tmp/wfl.sh
