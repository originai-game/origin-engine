exec > /tmp/ship20.log 2>&1
cd /home/user/workspace/repo; . .agents/environment
D=/tmp/rtx/wt6; rm -rf $D; mkdir -p $D
cp $(grep 'unittests' /tmp/sh.test | grep -oE 'target/release/[^)]*') $D/bank; cp $(grep 'tests/' /tmp/sh.test | grep -oE 'target/release/[^)]*' | tail -1) $D/tests
for b in a m n; do cp /tmp/water-optics/waters-$b $D/; done; strip $D/bank $D/tests $D/waters-*
cp /tmp/job6.sh $D/job.sh; chmod +x $D/job.sh; tar czf $D.tar.gz -C $D .
for p in "water-lamps-2 n" "water-light-3 a"; do set -- $p; git checkout -q --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
NOCHECK=--no-check LAB=/tmp/world-night bash /tmp/rtx/stage2.sh ng$2 /tmp/og-l$2 /tmp/w-l$2.node /tmp/runs-night.sh; rm -rf /tmp/rtx/ng$2; done
git checkout -q --detach water-lamps-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
ls -la /tmp/rtx/{wt6,nga,ngn}.tar.gz; echo SHIP20DONE
