cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done31; exec > /tmp/fl/b31.log 2>&1
for k in old new; do
git checkout -q -f --detach origin/procgen-cliff-crack
[ $k = new ] && { git diff water-bed-foam 85a4fe61d2 -- crates | git apply --3way && git reset -q; }
git diff --stat | tail -1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A9 /tmp/sh.log; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-$k; cp target/release/libog_host_node.so /tmp/fl/$k.node
LAB=/tmp/fl/lab-r bash /tmp/rtx/stage2.sh r$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/r-$k.sh | tail -2
NOCHECK=--no-check LAB=/tmp/fl/lab-w bash /tmp/rtx/stage2.sh w$k /tmp/fl/og-$k /tmp/fl/$k.node /tmp/fl/w-$k.sh | tail -2
rm -rf /tmp/rtx/{r,w}$k; done
git checkout -q -f; echo DONE > /tmp/fl/done31
