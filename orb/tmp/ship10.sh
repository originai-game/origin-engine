until grep -q B3DONE /tmp/b3.log; do sleep 1; done
bash /tmp/b3.sh; cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship10.log 2>&1
grep -E "^error|EXIT|BUILT" /tmp/b3.log
git checkout -q --detach water-light-3; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; grep -oE 'target/release/[^)]*' /tmp/sh.log; tail -1 /tmp/sh.log
D=/tmp/rtx/wt1; cp $(grep 'unittests' /tmp/sh.log | grep -oE 'target/release/[^)]*') $D/bank; cp $(grep 'tests/' /tmp/sh.log | grep -oE 'target/release/[^)]*' | tail -1) $D/tests
$D/bank water 2>&1 | tail -3; $D/tests shaders 2>&1 | tail -3
for b in l1 l2 l3; do cp /tmp/water-optics/waters-$b $D/; done; strip $D/bank $D/tests $D/waters-*; tar czf $D.tar.gz -C $D .; ls -la $D.tar.gz
echo WT1
cp /tmp/medium.diag.rs crates/og-render/src/systems/water/medium.rs
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y8; cp target/release/libog_host_node.so /tmp/w-y8.node
git checkout -q crates/og-render/src/systems/water/medium.rs
bash /tmp/rtx/stage2.sh wy8 /tmp/og-y8 /tmp/w-y8.node /tmp/runs-10-ws.sh; rm -rf /tmp/rtx/wy8
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy8 /tmp/og-y8 /tmp/w-y8.node /tmp/runs-10-fw.sh; rm -rf /tmp/rtx/fy8
ls -la /tmp/rtx/{wy8,fy8}.tar.gz; echo PACKED10
bash scripts/check.sh > /tmp/check-l3.log 2>&1; echo "EXIT $?" >> /tmp/check-l3.log
git switch -q water-falls-edge; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo SHIP10DONE
