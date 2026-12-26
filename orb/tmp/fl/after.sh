while [ ! -e /tmp/fl/doneh ]; do sleep 3; done
bash /tmp/fl/chkb.sh water-carry-2
BR=water-carry-2 bash /tmp/fl/go.sh cargo test --release -p og-runtime particles; cp /tmp/sh.log /tmp/fl/e3.log
. /tmp/fl/bfn.sh; b water-carry-2 og-render --lib w7new > /tmp/fl/w7new.log 2>&1
echo d > /tmp/fl/doneq
