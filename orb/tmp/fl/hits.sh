# build the current branch's lib tests and pack the hits job
bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; rm -f /tmp/fl/doneh
T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cd /home/user/workspace/repo; cp $T /tmp/fl/t-lib
rm -f /tmp/fl/more; echo ${MORE:-} > /tmp/fl/more; bash /tmp/tank/pack.sh ${NAME:-h1} /tmp/fl/job-hits.sh /tmp/fl/t-lib /tmp/fl/more; echo d > /tmp/fl/doneh
