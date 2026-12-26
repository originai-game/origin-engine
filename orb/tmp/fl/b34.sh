cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done34 /tmp/fl/pk34*; exec > /tmp/fl/b34.log 2>&1
for k in main stack; do
[ $k = main ] && git checkout -q -f --detach 516cbf17a2 || git checkout -q -f --detach water-stack
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
if [ $k = main ]; then bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log; cp target/release/og /tmp/fl/og-$k; cp target/release/libog_host_node.so /tmp/fl/$k.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh a$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/a-fin.sh | tail -4; rm -rf /tmp/rtx/a$k; fi
NOCHECK=--no-check LAB=/tmp/fl/lab-w bash /tmp/rtx/stage2.sh b$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/w-fin.sh | tail -4
rm -rf /tmp/rtx/b$k; touch /tmp/fl/pk34-$k; done
bash /tmp/chk.sh; echo DONE > /tmp/fl/done34
