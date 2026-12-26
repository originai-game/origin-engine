cd /home/user/workspace/repo; . .agents/environment
norm() { sed -E 's/\([0-9]+\) panicked/panicked/; s/finished in .*//' "$1" | grep -vE '^\s*(Compiling|Finished|Running)|FAILED$' | sort; }
norm /tmp/rules-mine.log > /tmp/a; norm /tmp/rules-main.log > /tmp/b
echo "failure detail diff:"; diff /tmp/a /tmp/b && echo identical
grep -nE 'discards|^ +\("' /tmp/rules-mine.log | head -20
echo "#### og-render, all targets"
cargo test -q -j 16 --no-fail-fast -p og-render -p og-render-data > /tmp/render-all.log 2>&1
grep -E "test result|--- FAILED|^error" /tmp/render-all.log
git status --short; git grep -nE 'SCRATCH (write|solid)|OG_SCRATCH|scratch_cloth|scratch_t' -- crates || echo "no scratch left"
git fetch -q origin; git log --oneline HEAD..origin/main
