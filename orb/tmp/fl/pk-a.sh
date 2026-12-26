rm -f /tmp/fl/dones3; cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach water-sparks; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render-data --test particles; cp /tmp/sh.log /tmp/fl/s-cpu.log
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/new; cp /tmp/sh.log /tmp/sh-new.log
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-tests --test tests --no-run; T=$(grep -oE 'Executable tests/tests.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/effects; cp /tmp/sh.log /tmp/sh-eff.log
rm -f /tmp/rtx/s2.tar.gz; bash /tmp/tank/pack.sh s2 /tmp/fl/job-s2.sh /tmp/fl/new /tmp/fl/effects; echo d>/tmp/fl/dones3
