exec > /tmp/fl/b176.log 2>&1; rm -f /tmp/fl/done176
cd /home/user/workspace/repo; . .agents/environment
d=/tmp/rtx/t-fin; rm -rf $d; mkdir -p $d
T(){ git checkout -q -f --detach $1; bash /tmp/fast.sh cargo test --release -p og-render $3 --no-run; tail -1 /tmp/sh.log; strip -o $d/$2 $(grep -oE "target/release/build/og-render/[^)]*" /tmp/sh.log | tail -1); }
T water-depth-wip t-new "--test tests"; T water-depth-wip lib --lib
sed -e 's/ t-old//g' /tmp/rtx/t-dep/job.sh > $d/job.sh; chmod +x $d/job.sh; tar czf $d.tar.gz -C $d .; echo d > /tmp/fl/done176
