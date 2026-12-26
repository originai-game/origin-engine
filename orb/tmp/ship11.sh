cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship11.log 2>&1
git checkout -q --detach water-light-3; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; tail -1 /tmp/sh.log
D=/tmp/rtx/wt2; rm -rf $D; mkdir -p $D; cp $(grep 'unittests' /tmp/sh.log | grep -oE 'target/release/[^)]*') $D/bank; cp $(grep 'tests/' /tmp/sh.log | grep -oE 'target/release/[^)]*' | tail -1) $D/tests
$D/bank water 2>&1 | tail -2
cp /tmp/water-optics/waters-l{1,2,4} $D/; strip $D/bank $D/tests $D/waters-*
sed -e 's/for b in waters-l1 waters-l2 waters-l3; do timeout 300/for b in waters-l1 waters-l2 waters-l4; do timeout 400/' -e 's/for b in waters-l1 waters-l2 waters-l3; do timeout 200/for b in waters-l2 waters-l4; do timeout 200/' -e 's/shot level-,crest-,under-coastal,under-lake-front-deep,under-lake-back-deep,shadowed/shot -/' /tmp/rtx/wt1/job.sh > $D/job.sh; chmod +x $D/job.sh; grep -n "for b" $D/job.sh; tar czf $D.tar.gz -C $D .
echo WT2
cp /tmp/medium.diag.rs crates/og-render/src/systems/water/medium.rs
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y9; cp target/release/libog_host_node.so /tmp/w-y9.node
git checkout -q crates/og-render/src/systems/water/medium.rs
bash /tmp/rtx/stage2.sh wy9 /tmp/og-y9 /tmp/w-y9.node /tmp/runs-10-ws.sh; rm -rf /tmp/rtx/wy9
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy9 /tmp/og-y9 /tmp/w-y9.node /tmp/runs-10-fw.sh; rm -rf /tmp/rtx/fy9
ls -la /tmp/rtx/{wt2,wy9,fy9}.tar.gz; echo PACKED11
bash scripts/check.sh > /tmp/check-l3.log 2>&1; echo "EXIT $?" >> /tmp/check-l3.log
git status --short | head; echo SHIP11DONE
