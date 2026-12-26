exec > /tmp/fl/b61.log 2>&1; rm -f /tmp/fl/done61
cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f; git checkout -q -f --detach water-solids; git status --short | head -3; git log --oneline -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A6 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-c61 && cp target/release/libog_host_node.so /tmp/fl/c61.node
NOCHECK=--no-check LAB=/tmp/fl/lab-c bash /tmp/rtx/stage2.sh c61 /tmp/fl/og-c61 /tmp/fl/c61.node /tmp/fl/v61.sh | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/c61.dump /tmp/rtx/c61.in; echo PK
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; grep -E "^error|Executable|EXIT" /tmp/sh.log
cp $(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-lib
cp $(grep -oE 'Executable tests/.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/') /tmp/fl/t-it
bash /tmp/tank/pack.sh tf61 /tmp/fl/job-60.sh /tmp/fl/t-lib /tmp/fl/t-it; echo TP
bash /tmp/fast.sh cargo test --release --no-fail-fast -p og-physics -p og-render-data -p og-runtime; grep -E "^test result|FAILED|EXIT" /tmp/sh.log; cp /tmp/sh.log /tmp/fl/t61.log
bash /tmp/chk.sh; tail -3 /tmp/check.log; echo DONE > /tmp/fl/done61
