exec > /tmp/ship15.log 2>&1
cd /home/user/workspace/repo; . .agents/environment; git checkout -q --detach water-lamps
bash /tmp/build2.sh water-lamps waters-l6
cd /home/user/workspace/repo
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; tail -1 /tmp/sh.log
D=/tmp/rtx/wt4; rm -rf $D; mkdir -p $D; cp $(grep 'unittests' /tmp/sh.log | grep -oE 'target/release/[^)]*') $D/bank; cp $(grep 'tests/' /tmp/sh.log | grep -oE 'target/release/[^)]*' | tail -1) $D/tests
(cd crates/og-render; $D/tests shaders 2>&1 | tail -3; $D/tests volumetric --list 2>/dev/null)
cp /tmp/water-optics/waters-l4b $D/waters-a; cp /tmp/water-optics/waters-l6 $D/waters-b; strip $D/bank $D/tests $D/waters-*
sed -e 's/for b in waters-l1 waters-l2 waters-l3; do timeout 300/for b in waters-a waters-b; do timeout 400/' -e 's/for k in 1 2; do for b in waters-l1 waters-l2 waters-l3/for k in 1 2 3; do for b in waters-a waters-b/' -e 's/shot level-[^;]*;/shot eye-,-lamps,shadowed-4;/' -e 's/time shadowed-0[^;]*;/time shadowed-0,shadowed-2,shadowed-4,shadowed-8,sunken-0,sunken-2,sunken-4,sunken-8,under-lake-front-deep;/' /tmp/rtx/wt1/job.sh > $D/job.sh
sed -i 's|^exit 0|timeout 300 ./tests volumetric --include-ignored; echo "exit volt $?"; timeout 400 ./bank fluid --include-ignored; echo "exit fluid $?"\nexit 0|' $D/job.sh
chmod +x $D/job.sh; grep -n "for b" $D/job.sh; tail -5 $D/job.sh; tar czf $D.tar.gz -C $D .; ls -la $D.tar.gz; echo SHIPDONE
