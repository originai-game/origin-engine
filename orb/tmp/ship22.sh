cd /home/user/workspace/repo; . .agents/environment; git checkout -q --detach water-lamps-2
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; cp /tmp/sh.log /tmp/sh.test
D=/tmp/rtx/wt7; rm -rf $D; mkdir -p $D
cp $(grep 'unittests' /tmp/sh.test | grep -oE 'target/release/[^)]*') $D/bank; cp $(grep 'tests/' /tmp/sh.test | grep -oE 'target/release/[^)]*' | tail -1) $D/tests
for b in a n p; do cp /tmp/water-optics/waters-$b $D/; done; strip $D/bank $D/tests $D/waters-*
cp /tmp/job7.sh $D/job.sh; chmod +x $D/job.sh; tar czf $D.tar.gz -C $D .; ls -la $D.tar.gz > /tmp/ship22.log; echo S22 >> /tmp/ship22.log
bash /tmp/chk.sh
