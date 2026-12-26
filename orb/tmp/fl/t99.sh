cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach water-shore-stage; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?" >> /tmp/gen.log
BR=water-shore-stage bash /tmp/fl/go.sh cargo test --release -p og-env -p og-runtime --lib -- a_bank currents
