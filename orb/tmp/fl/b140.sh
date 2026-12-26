exec > /tmp/fl/b140.log 2>&1; rm -f /tmp/fl/done140
cd /home/user/workspace/repo; . .agents/environment
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
for v in new old; do
git checkout -q -f --detach tpad-$v; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-p$v; cp target/release/libog_host_node.so /tmp/fl/p$v.node
ST /tmp/fl/lab-s pt-$v /tmp/fl/og-p$v /tmp/fl/p$v.node /tmp/fl/v-pad.sh
ST /tmp/fl/lab-a pi-$v /tmp/fl/og-p$v /tmp/fl/p$v.node /tmp/fl/v-pad-in.sh
ST /tmp/fl/lab-y by-$v /tmp/fl/og-p$v /tmp/fl/p$v.node /tmp/fl/v-bay.sh
[ $v = new ] && (cd packages/engine && OG_BIN=/tmp/fl/og-pnew OG_NATIVE_ADDON=/tmp/fl/pnew.node timeout 400 bun test tests/basin.test.ts 2>&1 | tail -6 | cut -c1-200)
echo d > /tmp/fl/done140$v
done
rm -f /tmp/fl/donek; bash /tmp/fl/chkb.sh water-sea-edge
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-render --lib shore; grep -E "^error|^test |EXIT" /tmp/sh.log
BR=water-sea-edge bash /tmp/fl/go.sh cargo test --release -p og-render --test tests shaders; grep -E "^test |EXIT" /tmp/sh.log
echo d > /tmp/fl/done140
