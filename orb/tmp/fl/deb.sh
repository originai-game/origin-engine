rm -f /tmp/fl/donep
for v in base new; do B=water-debris-cost; [ $v = base ] && B=water-debris-cost-base
BR=$B bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/$v; cp /tmp/sh.log /tmp/sh-$v.log; done
bash /tmp/tank/pack.sh d1 /tmp/fl/job-deb.sh /tmp/fl/base /tmp/fl/new
bash /tmp/fl/chkb.sh water-debris; echo d>/tmp/fl/donep
