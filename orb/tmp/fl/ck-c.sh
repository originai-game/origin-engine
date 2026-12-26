while [ ! -f /tmp/fl/dones4 ]; do sleep 1; done; rm -f /tmp/fl/donec5
bash /tmp/fl/chkb.sh water-thin-walls-2; cp /tmp/check.log /tmp/fl/ck-thin.log
BR=water-thin-walls-2 bash /tmp/fl/go.sh cargo test --release -p og-env --lib; cp /tmp/sh.log /tmp/fl/env-thin.log
bash /tmp/fl/chkb.sh water-sparks; cp /tmp/check.log /tmp/fl/ck-sparks.log
echo d > /tmp/fl/donec5
