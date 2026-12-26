set -e
cd /home/user/workspace/repo
git apply /tmp/water-diag/scratch.patch
trap 'cd /home/user/workspace/repo; git diff | cmp -s - /tmp/growth.patch || git apply -R /tmp/water-diag/scratch.patch; git diff | cmp - /tmp/growth.patch && echo "scratch off, only growth left"' EXIT
timeout 1500 /tmp/water-diag/build.sh g > /tmp/build-g.log 2>&1; cat /tmp/build-g.log
cd /tmp; SOLO=240 timeout 1200 /tmp/water-diag/lean.sh /tmp/og-g /tmp/w-g.node /tmp/dump-g 3.2 6 > /tmp/solo-g.log 2>&1 || true
P=/tmp/water-diag/venv/bin/python
$P /tmp/water-diag/why.py /tmp/dump-g 120 150 180 210 240
for d in dump-e dump-g; do echo "== $d"; for c in 120 180 240; do $P /tmp/water-diag/stats.py /tmp/$d $c | grep -aE 'secondary|, jet '; done; done
