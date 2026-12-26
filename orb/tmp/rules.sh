cd /home/user/workspace/repo; . .agents/environment
R="a_mechanism_names every_fragment_entry_has every_module_keeps"
git diff > /tmp/colliders-full.patch
echo "#### WITH CHANGE"; cargo test -q -j 16 -p og-render --test tests -- $R > /tmp/rules-mine.log 2>&1; tail -70 /tmp/rules-mine.log
echo "#### RUNTIME + ENV"; cargo test -q -j 16 --no-fail-fast -p og-runtime -p og-env > /tmp/runtime.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/runtime.log
echo "#### BASELINE"; git stash -q || exit 1
cargo test -q -j 16 -p og-render --test tests -- $R > /tmp/rules-main.log 2>&1
git stash pop -q; echo "pop $?"
tail -70 /tmp/rules-main.log
git diff | cmp - /tmp/colliders-full.patch && echo "worktree restored"
