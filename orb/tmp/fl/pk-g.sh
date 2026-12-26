rm -f /tmp/fl/doneg /tmp/fl/new
sed -n '/^b()/p' /tmp/fl/pk-f.sh > /tmp/fl/bfn.sh; . /tmp/fl/bfn.sh
b water-sparks-cost og-render --lib new
echo d>/tmp/fl/doneg
