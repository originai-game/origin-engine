cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done33 /tmp/fl/pk33*; exec > /tmp/fl/b33.log 2>&1
for k in main diag; do
if [ $k = main ]; then git checkout -q -f --detach 516cbf17a2; sed -i 's/^const LIMIT: usize = 1 << 20;/const LIMIT: usize = 1 << 21;/' crates/og-generation/src/riverbed.rs; R=/tmp/fl/a-fin.sh
else git checkout -q -f --detach water-stack; python3 /tmp/fl/diagw.py $PWD; R=/tmp/fl/dg-foam.sh; fi
git diff --stat | tail -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$k; cp target/release/libog_host_node.so /tmp/fl/$k.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh a$k /tmp/fl/og-$k /tmp/fl/$k.node $R | grep -vE RIVERS | tail -2
rm -rf /tmp/rtx/a$k; touch /tmp/fl/pk33-$k; done
rm -f /tmp/fl/og-new /tmp/fl/new.node
git checkout -q -f; git checkout -q --detach water-stack; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/chk.sh; echo DONE > /tmp/fl/done33
