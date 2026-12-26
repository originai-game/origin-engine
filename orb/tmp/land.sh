cd /home/user/workspace/repo; . .agents/environment
scripts/check.sh > /tmp/check.log 2>&1; rc=$?; grep -E "PASS|FAIL|FINISHED" /tmp/check.log; [ $rc = 0 ] || exit 1
cargo test -q -j 16 --no-fail-fast -p og-render > /tmp/render-g.log 2>&1; grep -E "test result|--- FAILED" /tmp/render-g.log; grep -E '"(fluid 3d|visual fluid)' /tmp/render-g.log
git status --short; git diff | cmp - /tmp/growth.patch || exit 1
git add crates/og-render-data/shaders/visual_fluid.wgsl
git commit -q -m "Let the air a fall moves through hasten the breaking of its water" -m "A ligament's growth counted surface tension alone, so thick necks reached
the foot of a six metre fall unbroken and were drawn as long threads. At
9 m/s the air's pressure on their waves about doubles the growth. Take it from Weber's
relation with Sterling & Sleicher's measured air term.

In world-study's fall, solved alone to tick 240, the share of the jet still
whole past 3.5 m goes from 12% to none; the first metre is as it was.

Amp-Thread-ID: https://ampcode.com/threads/T-01a29a8c-058a-704b-8521-76afb1dadaac
Co-authored-by: FAN <xiaomao2026@gmail.com>"
git push -q origin HEAD:refs/heads/water-fluid-rules 2>&1 | grep -iE 'error|reject'
git fetch -q origin; git log --format='%H %s' origin/main..HEAD; echo "remote $(git rev-parse origin/water-fluid-rules)"; echo "main ahead by $(git rev-list --count HEAD..origin/main)"
