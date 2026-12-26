cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship3.log 2>&1
V=/tmp/world-study/src/valley.ts
one() { # tag
  OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?"
  cargo build --release -p og-cli -p og-host-node > /tmp/build-$1.log 2>&1 || { echo "BUILD FAILED $1"; tail -20 /tmp/build-$1.log; return 1; }
  cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node
}
git checkout -q lip-before && one y0
cp $V /tmp/valley.keep; sed -i 's#s.length/9#s.length/8#; s#s\[9\*i#s[8*i#g' $V
bash /tmp/rtx/stage2.sh wy0 /tmp/og-y0 /tmp/w-y0.node /tmp/runs-y-ws.sh; cp /tmp/valley.keep $V
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy0 /tmp/og-y0 /tmp/w-y0.node /tmp/runs-y-shots.sh; echo PACK0
rm -rf /tmp/rtx/wy0 /tmp/rtx/fy0 /tmp/og-y0 /tmp/w-y0.node
git checkout -q water-lip-bed && one y1
bash /tmp/rtx/stage2.sh wy1 /tmp/og-y1 /tmp/w-y1.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy1
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy1 /tmp/og-y1 /tmp/w-y1.node /tmp/runs-y-shots.sh
bash /tmp/rtx/tools/vid.sh fy1 /tmp/runs-y-fw.sh; echo PACK1
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; mkdir -p /tmp/rtx/ft3; cp "$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1)" /tmp/rtx/ft3/bank; strip /tmp/rtx/ft3/bank; cp /tmp/rtx/ft2/job.sh /tmp/rtx/ft3/; tar czf /tmp/rtx/ft3.tar.gz -C /tmp/rtx/ft3 .; echo PACKT
(cd packages/engine && bun test tests/basin.test.ts) > /tmp/basin.log 2>&1; echo "basin $?"
bash /tmp/chk.sh; echo SHIP3DONE
