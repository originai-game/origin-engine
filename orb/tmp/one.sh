cd /home/user/workspace/repo; . .agents/environment; git status --short; git log --oneline -1
python3 -I /tmp/one.py; git diff > /tmp/one.patch
mkdir -p crates/og-render/examples; cp /tmp/water-optics/waters.rs crates/og-render/examples/
bash /tmp/fast.sh cargo build --release -p og-render --example waters; tail -1 /tmp/sh.log; cp target/release/examples/waters /tmp/water-optics/waters-l5; rm -r crates/og-render/examples; git checkout -q crates
D=/tmp/rtx/wt3; mkdir -p $D; cp /tmp/water-optics/waters-l5 $D/; cp /tmp/water-optics/waters-l4 $D/; strip $D/waters-*
grep -vE "bank|tests" /tmp/rtx/wt2/job.sh | sed -e 's/waters-l1 waters-l2 waters-l4/waters-l5/' -e 's/for b in waters-l2 waters-l4/for b in waters-l4 waters-l5/' -e 's/shot -/shot shadowed,-lamps/' > $D/job.sh; chmod +x $D/job.sh; tar czf $D.tar.gz -C $D .; echo ONEDONE
