cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done32 /tmp/fl/pk32; exec > /tmp/fl/b32.log 2>&1
for k in main stack; do
[ $k = main ] && git checkout -q -f --detach 516cbf17a2 || git checkout -q -f --detach water-stack
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$k; cp target/release/libog_host_node.so /tmp/fl/$k.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh a$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/a-fin.sh | tail -2
NOCHECK=--no-check LAB=/tmp/fl/lab-w bash /tmp/rtx/stage2.sh b$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/w-new.sh | tail -2
rm -rf /tmp/rtx/{a,b}$k; touch /tmp/fl/pk-$k; done
bash /tmp/fast.sh cargo test --release -p og-render --lib water; cp /tmp/sh.log /tmp/fl/t32.log
cp $(ls -t target/release/build/og-render/*/out/og_render-* | grep -v '\.d$' | head -1) /tmp/fl/bank-fin
bash /tmp/tank/pack.sh tf4 /tmp/fl/job-fin.sh /tmp/fl/bank-fin; touch /tmp/fl/pk32
bash /tmp/chk.sh; echo DONE > /tmp/fl/done32
