cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done17; exec > /tmp/fl/b17.log 2>&1
for k in a r; do
if [ $k = a ]; then git checkout -q -f --detach fin-2; else git checkout -q -f --detach origin/procgen-cliff-crack; git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q; fi
python3 /tmp/fl/dump.py $PWD
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-d; cp target/release/libog_host_node.so /tmp/fl/d.node; rm -rf /tmp/rd-$k; mkdir -p /tmp/rd-$k
(cd /tmp/fl/lab-$k && PATH=/tmp/fakebun:$PATH OG_RIVER_DUMP=/tmp/rd-$k OG_NATIVE_ADDON=/tmp/fl/d.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 300 /tmp/fl/og-d run . --headless --seed 5381 --commands 0.1:quit --json | tail -1 | cut -c1-200)
ls -la /tmp/rd-$k; git checkout -q -f
done; echo DONE > /tmp/fl/done17
