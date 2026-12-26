cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done25; exec > /tmp/fl/b25.log 2>&1
for k in a r; do
if [ $k = a ]; then git checkout -q -f --detach fin-2; n=sa2; L=/tmp/fl/lab-a; R=/tmp/fl/dg2.sh; else git checkout -q -f --detach origin/procgen-cliff-crack; git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q; n=sr2; L=/tmp/fl/lab-r; R=/tmp/fl/dg3.sh; fi
(cd /tmp/wl && git diff) | git apply || echo APPLYFAIL
python3 /tmp/fl/diagw.py $PWD; git diff --stat
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-dg; cp target/release/libog_host_node.so /tmp/fl/dg.node
LAB=$L bash /tmp/rtx/stage2.sh $n /tmp/fl/og-dg /tmp/fl/dg.node $R | tail -2; rm -rf /tmp/rtx/$n; done
git checkout -q -f; echo DONE > /tmp/fl/done25
