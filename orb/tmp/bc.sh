cd /home/user/workspace/repo; . .agents/environment
one(){ bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -2 /tmp/sh.log; cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node; bash /tmp/rtx/stage2.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-bc.sh 2>&1 | tail -2; echo "PACKED $1 $(git rev-parse --short HEAD)"; }
one bn
git switch -q --detach water-bank-cost~1 && one bo
git switch -q water-bank-cost
echo BCDONE
