while ! grep -q EACHDONE /tmp/each.log; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/each2.log 2>&1
git checkout -q water-lip-bed~6; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
for c in water-lip-bed~8 water-lip-bed~7 water-lip-bed~6; do git checkout -q $c; echo "== $(git log --oneline -1)"; cargo clippy --workspace --all-targets -- -D warnings 2>&1 | grep -E "^error|Finished" -A6 | head -20; done
git checkout -q water-lip-bed; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo EACH2DONE
