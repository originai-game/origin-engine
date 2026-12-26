rm -f /tmp/fl/dones5
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-tests --test tests --no-run; T=$(grep -oE '\(target/[^)]*tests-[^)]*\)' /tmp/sh.log | tr -d '()' | tail -1); cp /home/user/workspace/repo/$T /tmp/fl/effects; tail -1 /tmp/sh.log > /tmp/fl/pkd.log
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/new; tail -1 /tmp/sh.log >> /tmp/fl/pkd.log
bash /tmp/tank/pack.sh s5 /tmp/fl/job-s5.sh /tmp/fl/new /tmp/fl/effects; echo d>/tmp/fl/dones5
bash /tmp/fl/chkb.sh water-sparks; cp /tmp/check.log /tmp/fl/ck-sparks2.log; bash /tmp/fl/chkb.sh water-debris; cp /tmp/check.log /tmp/fl/ck-debris2.log; echo d > /tmp/fl/dones6
