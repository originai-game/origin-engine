rm -f /tmp/fl/donep
for v in base new; do B=water-hits; [ $v = base ] && B=water-hits-base
BR=$B bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/$v; cp /tmp/sh.log /tmp/sh-$v.log; done
bash /tmp/tank/pack.sh h8 /tmp/fl/job-hits.sh /tmp/fl/base /tmp/fl/new; echo d>/tmp/fl/donep
