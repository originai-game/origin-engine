rm -f /tmp/fl/donef /tmp/fl/new /tmp/fl/base
b(){ BR=$1 bash /tmp/fl/go.sh cargo test --release -p $2 $3 --no-run; cp /tmp/sh.log /tmp/fl/f-$4.log; f=$(grep -oE 'Executable .*\(([^)]*)\)' /tmp/sh.log | tail -1 | sed 's/.*(\(.*\))/\1/'); cd /home/user/workspace/repo; [ -n "$f" ] && cp "$f" /tmp/fl/$4; }
b water-sparks-cost og-render --lib new

b water-sparks-cost-base og-render --lib base
echo d>/tmp/fl/donef
