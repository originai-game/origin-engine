cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done35 /tmp/fl/pk35*; exec > /tmp/fl/b35.log 2>&1
P() { NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-$3 /tmp/fl/$3.node $4 | grep -E "tar.gz|rror" ; rm -rf /tmp/rtx/$2 /tmp/rtx/$2.dump /tmp/rtx/$2.in; }
git checkout -q -f --detach water-stack; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
P /tmp/fl/lab-a astone diag /tmp/fl/dg-stone.sh; touch /tmp/fl/pk35-stone; rm -f /tmp/fl/og-diag /tmp/fl/diag.node
git checkout -q -f --detach 516cbf17a2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
if grep -q "EXIT 0" /tmp/sh.log; then cp target/release/og /tmp/fl/og-main; cp target/release/libog_host_node.so /tmp/fl/main.node
P /tmp/fl/lab-a amain main /tmp/fl/a-fin.sh; P /tmp/fl/lab-w bmain main /tmp/fl/w-new.sh; touch /tmp/fl/pk35-main; fi
df -h / | tail -1; echo DONE > /tmp/fl/done35
