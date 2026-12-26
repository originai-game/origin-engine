exec > /tmp/fl/b191.log 2>&1; rm -f /tmp/fl/done191
while [ ! -f /tmp/fl/done190 ]; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment
eval "$(sed -n '/^ST()/p' /tmp/fl/b175.sh)"
ST /tmp/fl/lab-x x-img /tmp/fl/v-x.sh
git checkout -q -f --detach water-effect-stir
bash /tmp/fast.sh cargo test --release -p og-physics --test tests buoyancy; grep -E '^error|^test |FAILED|panicked|EXIT' -A6 /tmp/sh.log | tail -40
d=/tmp/rtx/t-x; rm -rf $d; mkdir -p $d
T(){ bash /tmp/fast.sh cargo test --release -p og-render $2 --no-run; grep -E '^error' -A8 /tmp/sh.log | head -40; tail -1 /tmp/sh.log; strip -o $d/$1 $(grep -oE "target/release/build/og-render/[^)]*" /tmp/sh.log | tail -1); }
T t-new "--test tests"; T lib --lib
$d/lib disturbance 2>&1 | tail -8
sed -n "/^cat > \$d\/job.sh/,/^J$/p" /tmp/fl/b182.sh | sed '1d;$d' > $d/job.sh
chmod +x $d/job.sh; tar czf $d.tar.gz -C $d .; ls -la $d.tar.gz; echo d > /tmp/fl/done191
