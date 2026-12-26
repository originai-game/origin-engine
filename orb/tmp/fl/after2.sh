while [ ! -e /tmp/fl/done90 ]; do sleep 3; done
(cd /home/user/workspace/repo; . .agents/environment; bash scripts/clean-targets.sh; df -h / | tail -1) > /tmp/fl/clean.log 2>&1
bash /tmp/fl/chkb.sh water-carry-3; cp /tmp/check.log /tmp/fl/ck-carry3.log
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-runtime particles; cp /tmp/sh.log /tmp/fl/e3.log
. /tmp/fl/bfn.sh; b water-carry-3 og-render --lib w7new
bash /tmp/fl/chkb.sh water-fall-slots; cp /tmp/check.log /tmp/fl/ck-slots.log
echo d > /tmp/fl/doneq2
