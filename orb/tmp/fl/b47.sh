exec > /tmp/fl/b47.log 2>&1; rm -f /tmp/fl/done47
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach water-main; (cd /tmp/wl && git diff HEAD) | git apply; git diff --stat | cat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; grep -E "^error|Executable|EXIT" /tmp/sh.log
cp $(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-lib
cp $(grep -oE 'Executable tests/.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-it
bash /tmp/tank/pack.sh tf47 /tmp/fl/job-43.sh /tmp/fl/t-lib /tmp/fl/t-it
bash /tmp/chk.sh; tail -3 /tmp/check.log; git checkout -q -f; echo DONE > /tmp/fl/done47
