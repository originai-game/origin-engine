cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/lightchk.log 2>&1
git checkout -q --detach water-light-2; git log --oneline -3; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/w8.sh; grep -E "test result: F|panicked|^error" -A4 /tmp/w8.log
bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders; grep "test result" /tmp/sh.log
bash /tmp/chk.sh; tail -2 /tmp/check.log
for c in 2 1; do git checkout -q --detach water-light-2~$c; echo "== $(git log --oneline -1)"; cargo clippy --workspace --all-targets -- -D warnings 2>&1 | grep -E "^error|Finished" -A6 | head; done
git switch -q water-falls-land; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo LIGHTDONE
