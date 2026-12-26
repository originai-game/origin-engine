exec > /tmp/fl/b42.log 2>&1
while [ ! -e /tmp/fl/done41 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done42
pack() { NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh $1 $2 $3 $4 | grep -E "tar.gz|build id|rror"; rm -rf /tmp/rtx/$1 /tmp/rtx/$1.dump /tmp/rtx/$1.in; }


for h in 53e9fc101c 516cbf17a2 336087206b; do
  echo "== $h $(date +%T)"; git checkout -q -f --detach $h
  OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
  bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
  grep -q "EXIT 0" /tmp/sh.log && cp target/release/og /tmp/fl/og-b && cp target/release/libog_host_node.so /tmp/fl/b.node && pack c-$h /tmp/fl/og-b /tmp/fl/b.node /tmp/fl/c42.sh
  df -h /tmp | tail -1
done
git checkout -q -f --detach water-stack; echo DONE > /tmp/fl/done42
