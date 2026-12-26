rm -f /tmp/fl/donep
for v in base new; do B=water-sparks; [ $v = base ] && B=water-sparks-base
BR=$B bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/$v; cp /tmp/sh.log /tmp/sh-$v.log; done
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-tests --test effects --no-run; T=$(grep -oE 'Executable tests/effects.*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/effects; cp /tmp/sh.log /tmp/sh-eff.log
bash /tmp/tank/pack.sh s1 /tmp/fl/job-spk.sh /tmp/fl/base /tmp/fl/new /tmp/fl/effects; echo d>/tmp/fl/dones1
bash /tmp/fl/chkb.sh water-sparks; echo d>/tmp/fl/donep
